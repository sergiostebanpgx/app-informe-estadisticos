//! Lectura del «LISTADO GENERAL DE ESTUDIANTES» de Syscolegios (.xlsx, .xls, .csv o la hoja dentro de
//! un F-COL-31). Reconoce las columnas por su nombre: Curso, Doc, Apellidos, Nombres, Código, Edad y Género.

use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::json;

use super::com;
use crate::dominio::formato as F;
use crate::nucleo::texto::{int_texto, lineas, normalizar, recortar};
use crate::nucleo::{Error, Resultado};
use crate::xlsx::{Libro, Valor};

pub const ESTADO_ACTIVO: &str = "activo";
/// «No legalizado»: antiguo pendiente por formalizar matrícula (columna D).
pub const ESTADO_PENDIENTE: &str = "pendiente";
pub const ESTADO_RETIRADO: &str = "retirado";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EstudianteLeido {
    pub curso: String,
    pub doc: String,
    pub apellidos: String,
    pub nombres: String,
    pub codigo: String,
    pub edad: Option<i64>,
    pub genero: String,
    pub estado: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DatosListado {
    pub hoja: String,
    pub fecha_generacion: Option<String>,
    pub estudiantes: Vec<EstudianteLeido>,
    pub errores: Vec<String>,
    pub columnas: Vec<String>,
}

fn txt(v: &Valor) -> String {
    match v {
        Valor::Vacio => String::new(),
        Valor::Real(x) if x.fract() == 0.0 && x.is_finite() => recortar(&format!("{}", *x as i64)).to_string(),
        otro => recortar(&otro.to_string()).to_string(),
    }
}

fn doc(v: &Valor) -> String {
    txt(v).chars().filter(|c| !(c.is_whitespace() || *c == '.' || ('\u{1c}'..='\u{1f}').contains(c))).collect()
}

fn genero(v: &Valor) -> &'static str {
    let t = normalizar(Some(&txt(v)));
    if t.starts_with('F') || t.starts_with("MUJER") {
        "F"
    } else if t.starts_with("MASC") || t.starts_with("HOMBRE") || t == "M" {
        "M"
    } else {
        ""
    }
}

/// Estado del estudiante en Syscolegios (columna «Estado» del Reporte mensual de matrículas, hoja BD).
/// Si el archivo no trae la columna (Listado general), todos los estudiantes son activos.
fn estado(v: &Valor) -> String {
    let t = normalizar(Some(&txt(v)));
    if t.is_empty() || matches!(t.as_str(), "ACTIVO" | "ACTIVA" | "MATRICULADO" | "MATRICULADA") {
        return ESTADO_ACTIVO.into();
    }
    if ["LEGALIZ", "PENDIENTE", "PREMATRICUL", "FORMALIZ"].iter().any(|k| t.contains(k)) {
        return ESTADO_PENDIENTE.into();
    }
    if ["RETIR", "CANCEL", "DESERT", "INACTIV"].iter().any(|k| t.contains(k)) {
        return ESTADO_RETIRADO.into();
    }
    t.to_lowercase() // otro estado: se conserva y no se cuenta como vigente
}

fn edad(v: &Valor) -> Option<i64> {
    match v {
        Valor::Entero(i) => Some(*i),
        Valor::Real(x) if x.is_finite() => Some(x.trunc() as i64),
        Valor::Bool(b) => Some(i64::from(*b)),
        Valor::Texto(s) if !s.is_empty() => {
            let t = recortar(s);
            int_texto(t).or_else(|| t.parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| x.trunc() as i64))
        }
        _ => None,
    }
}

fn encabezados(fila: &[Valor]) -> Option<HashMap<&'static str, usize>> {
    let mut cols: HashMap<&'static str, usize> = HashMap::new();
    for (i, c) in fila.iter().enumerate() {
        let n = normalizar(Some(&txt(c)));
        let n = n.as_str();
        if n == "CURSO" {
            cols.insert("curso", i);
        } else if matches!(
            n,
            "DOC" | "DOCUMENTO" | "NO DOCUMENTO" | "NO. DOCUMENTO" | "NUMERO DOCUMENTO" | "DI" | "NO. DI"
        ) {
            cols.entry("doc").or_insert(i);
        } else if n == "APELLIDOS" {
            cols.insert("apellidos", i);
        } else if n == "NOMBRES" {
            cols.insert("nombres", i);
        } else if matches!(n, "CODIGO" | "COD" | "CODIGO ESTUDIANTE") {
            cols.insert("codigo", i);
        } else if n.starts_with("EDAD") && !n.contains("CUENTA") {
            cols.entry("edad").or_insert(i);
        } else if (n.starts_with("GENERO") || n.starts_with("SEXO")) && !n.contains("CUENTA") {
            cols.entry("genero").or_insert(i);
        } else if matches!(n, "ESTADO" | "ESTADO ESTUDIANTE" | "ESTADO MATRICULA") {
            cols.entry("estado").or_insert(i);
        }
    }
    ["curso", "doc", "apellidos"].iter().all(|k| cols.contains_key(k)).then_some(cols)
}

static GENERADO: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"GENERADO EL\s+(\d{4}-\d{2}-\d{2})(?:\s+(\d{2}:\d{2}(?::\d{2})?))?").ok());

fn de_filas(filas: &[Vec<Valor>], hoja: &str) -> Option<DatosListado> {
    let mut fecha = None;
    let mut encontrado = None;
    for (i, fila) in filas.iter().take(40).enumerate() {
        for c in fila {
            if let Some(re) = GENERADO.as_ref()
                && let Some(m) = re.captures(&txt(c).to_uppercase())
            {
                let dia = m.get(1).map_or("", |x| x.as_str());
                let hora = m.get(2).map_or("", |x| x.as_str());
                fecha = Some(recortar(&format!("{dia} {hora}")).to_string());
            }
        }
        if let Some(cols) = encabezados(fila) {
            encontrado = Some((cols, i + 1));
            break;
        }
    }
    let (cols, inicio) = encontrado?;
    let mut estudiantes = Vec::new();
    let mut errores = Vec::new();
    let mut vacias = 0;
    let mut vistos: HashMap<String, usize> = HashMap::new();
    let vacio = Valor::Vacio;
    for (j, fila) in filas.iter().enumerate().skip(inicio).map(|(i, f)| (i + 1, f)) {
        let val = |k: &str| cols.get(k).and_then(|&i| fila.get(i)).unwrap_or(&vacio);
        let curso_txt = txt(val("curso"));
        if curso_txt.is_empty() {
            vacias += 1;
            if vacias >= 3 {
                break;
            }
            continue;
        }
        vacias = 0;
        let curso = F::CURSOS.iter().find(|c| c.to_uppercase() == curso_txt.to_uppercase());
        let d = doc(val("doc"));
        let (apellidos, nombres) = (txt(val("apellidos")), txt(val("nombres")));
        let Some(curso) = curso else {
            errores.push(format!("Fila {j}: curso «{curso_txt}» no existe en el formato (Jd01 … 1103)."));
            continue;
        };
        if d.is_empty() {
            errores.push(format!("Fila {j}: estudiante sin documento ({apellidos} {nombres})."));
            continue;
        }
        if let Some(previa) = vistos.get(&d) {
            errores.push(format!("Fila {j}: documento {d} repetido (también en la fila {previa})."));
            continue;
        }
        vistos.insert(d.clone(), j);
        estudiantes.push(EstudianteLeido {
            curso: (*curso).to_string(),
            doc: d,
            apellidos,
            nombres,
            codigo: txt(val("codigo")),
            edad: edad(val("edad")),
            genero: genero(val("genero")).to_string(),
            estado: estado(val("estado")),
        });
    }
    let mut columnas: Vec<String> = cols
        .keys()
        .filter(|k| matches!(**k, "edad" | "genero" | "estado" | "codigo" | "nombres"))
        .map(|k| (*k).to_string())
        .collect();
    columnas.sort();
    Some(DatosListado { hoja: hoja.to_string(), fecha_generacion: fecha, estudiantes, errores, columnas })
}

/// Separa una línea CSV (dialecto de Excel: comillas dobles, «""» dentro de comillas).
fn campos_csv(linea: &str, sep: char) -> Vec<String> {
    if linea.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut campo = String::new();
    let mut chars = linea.chars().peekable();
    let mut al_inicio = true;
    let mut entre_comillas = false;
    while let Some(c) = chars.next() {
        if entre_comillas {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    campo.push('"');
                    chars.next();
                } else {
                    entre_comillas = false;
                }
            } else {
                campo.push(c);
            }
        } else if c == sep {
            out.push(std::mem::take(&mut campo));
            al_inicio = true;
            continue;
        } else if c == '"' && al_inicio {
            entre_comillas = true;
        } else {
            campo.push(c);
        }
        al_inicio = false;
    }
    out.push(campo);
    out
}

fn leer_csv(ruta: &Path) -> Resultado<DatosListado> {
    let bytes = std::fs::read(ruta)?;
    let texto = String::from_utf8_lossy(&bytes);
    let texto = texto.strip_prefix('\u{feff}').unwrap_or(&texto);
    let todas = lineas(texto);
    // El título («LISTADO GENERAL…») no lleva separadores: se elige el más frecuente en las primeras líneas
    let muestra = todas.iter().take(15).copied().collect::<Vec<_>>().join("\n");
    let mut separador = ';';
    let mut mejor = muestra.matches(';').count();
    for s in [',', '\t'] {
        let n = muestra.matches(s).count();
        if n > mejor {
            separador = s;
            mejor = n;
        }
    }
    let filas: Vec<Vec<Valor>> =
        todas.iter().map(|l| campos_csv(l, separador).into_iter().map(Valor::Texto).collect()).collect();
    de_filas(&filas, "csv").ok_or_else(|| {
        Error::negocio("El archivo no tiene las columnas Curso, Doc y Apellidos del listado de Syscolegios.")
    })
}

/// Lee el listado desde .xlsx/.xlsm, .xls (convertido con Excel) o .csv.
pub fn leer_listado(ruta: &Path) -> Resultado<DatosListado> {
    let ext = ruta.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "csv" {
        return leer_csv(ruta);
    }
    if matches!(ext.as_str(), "xls" | "xlsb" | "ods") {
        let tmp = tempfile::tempdir()?;
        let destino = tmp.path().join("listado.xlsx");
        com::ejecutar(&json!({
            "archivo": ruta.to_string_lossy(), "guardar": false, "guardar_como": destino.to_string_lossy(),
        }))?;
        return leer_listado(&destino);
    }
    let libro = Libro::abrir(ruta).map_err(|e| Error::negocio(format!("No se pudo leer el archivo: {e}")))?;
    let mut mejor: Option<DatosListado> = None;
    for nombre in libro.nombres() {
        let hoja = libro.hoja(&nombre)?;
        let filas = hoja.filas_valores(true);
        if let Some(r) = de_filas(&filas, &nombre)
            && mejor.as_ref().is_none_or(|m| r.estudiantes.len() > m.estudiantes.len())
        {
            mejor = Some(r);
        }
    }
    let mejor = mejor.ok_or_else(|| {
        Error::negocio(
            "No se encontró el listado de estudiantes (columnas Curso, Doc, Apellidos, Nombres, Código, Edad y Género) en ninguna hoja del archivo.",
        )
    })?;
    if mejor.estudiantes.is_empty() {
        return Err(Error::negocio("El listado no tiene estudiantes."));
    }
    Ok(mejor)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn escribir(nombre: &str, texto: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("fcol31_listado_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let ruta = dir.join(nombre);
        let _ = std::fs::write(&ruta, texto);
        ruta
    }

    #[test]
    fn csv_con_curso_invalido() {
        let ruta = escribir(
            "listado.csv",
            "LISTADO GENERAL DE ESTUDIANTES GENERADO EL 2030-01-30 10:00:00\n\
             Curso;Doc;Apellidos;Nombres;Codigo;Edad del Estudiante;Género del Estudiante\n\
             101;1001;PEREZ;ANA;00010;6;Femenino\n\
             jd01;1002;GOMEZ;LUIS;00011;4;Masculino\n\
             Noveno A;1003;RUIZ;EVA;00012;14;Femenino\n",
        );
        let r = leer_listado(&ruta).unwrap();
        assert_eq!(r.fecha_generacion.as_deref(), Some("2030-01-30 10:00:00"));
        assert_eq!(r.estudiantes.iter().map(|e| e.curso.as_str()).collect::<Vec<_>>(), vec!["101", "Jd01"]);
        assert_eq!(r.estudiantes[0].codigo, "00010"); // conserva ceros a la izquierda
        assert_eq!(r.errores.len(), 1);
        assert!(r.estudiantes.iter().all(|e| e.estado == "activo")); // sin columna Estado: todos activos
    }

    #[test]
    fn reporte_mensual_con_estado() {
        let ruta = escribir(
            "reporte_mensual.csv",
            "Código;Grado;Curso;Documento;Nombres;Apellidos;Estado\n\
             01012;JARDIN;Jd01;1001;ANA;PEREZ;Activo\n\
             00929;TRANSICIÓN;Tr01;1002;EVELYN;ROJAS;No legalizado\n\
             00918;TRANSICIÓN;Tr02;1003;VALERY;MONTAÑA;Retirado\n",
        );
        let r = leer_listado(&ruta).unwrap();
        assert_eq!(
            r.estudiantes.iter().map(|e| e.estado.as_str()).collect::<Vec<_>>(),
            vec!["activo", "pendiente", "retirado"]
        );
        assert!(!r.columnas.contains(&"edad".to_string()));
        assert!(r.columnas.contains(&"estado".to_string()));
    }

    #[test]
    fn campos_csv_con_comillas() {
        assert_eq!(campos_csv("a;\"b;c\";\"d\"\"e\"", ';'), vec!["a", "b;c", "d\"e"]);
        assert_eq!(campos_csv("", ';'), Vec::<String>::new());
    }
}
