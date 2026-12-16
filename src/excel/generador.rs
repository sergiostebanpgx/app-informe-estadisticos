//! Generación del archivo Excel oficial a partir de los datos del período.
//!
//! 1. Validar los datos (los errores bloquean).
//! 2. Copiar la plantilla limpia (copia del formato oficial) y pedirle a Excel que escriba los datos,
//!    insertando filas en el detalle cuando hagan falta.
//! 3. Verificar el archivo resultante: fórmulas y totales recalculados por Excel, coincidencia
//!    detalle-cuadro leída del propio archivo, ausencia de XXX y textos guía, y fidelidad del formato.
//! 4. Solo si todo pasa, el archivo queda en la carpeta de reportes.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::com;
use super::fidelidad::{self, Opciones};
use super::plantilla::{preparar, sha256};
use super::soportes::{self, Textos};
use crate::dominio::calculo::{self as R, COLS, Periodo};
use crate::dominio::conciliacion as SY;
use crate::dominio::formato::{self as F, Distribucion};
use crate::dominio::mensajes::{ERROR, Item, Ref, item};
use crate::dominio::validacion::{self as V, Listas};
use crate::nucleo::db::ahora;
use crate::nucleo::texto::parse_fecha;
use crate::nucleo::{Db, Error, Resultado, Rutas, json_py};
use crate::xlsx::estilos::color_visible;
use crate::xlsx::{Hoja, Libro, Valor, Vista};

static PARECE_NUMERO_O_FECHA: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^\s*[-+=@]|^\s*[\d.,/\- ]+\s*$").ok());

/// Una escritura del trabajo. `texto` None = se decide según el valor (números y fechas como texto literal).
fn w(hoja: &str, celda: &str, valor: Value, texto: Option<bool>) -> Value {
    let texto = texto.unwrap_or_else(|| match &valor {
        Value::String(s) => PARECE_NUMERO_O_FECHA.as_ref().is_some_and(|re| re.is_match(s)),
        _ => false,
    });
    json!({"hoja": hoja, "celda": celda, "valor": valor, "texto": texto})
}

/// Huella de los datos que van en el archivo: si cambia, el Excel generado ya no está vigente.
/// Mismo texto JSON que la versión anterior, para que las huellas ya guardadas sigan siendo válidas.
pub fn huella_datos(db: &Db, pid: i64) -> Resultado<String> {
    let q = R::cuadro(db, pid)?;
    let mut cuadro = Map::new();
    for (curso, c) in &q.cursos {
        let mut m = Map::new();
        m.insert("C".into(), json!(c.c));
        for col in &COLS[1..] {
            m.insert((*col).into(), json!(c.col(col)));
        }
        cuadro.insert((*curso).into(), Value::Object(m));
    }
    let p = &q.periodo;
    let datos = json!({
        "cuadro": cuadro,
        "detalle": R::filas_detalle(db, pid)?,
        "periodo": {"anio": p.anio, "mes": p.mes, "fecha_corte": p.fecha_corte, "version": p.version},
        "config": db.config()?,
    });
    let texto = json_py::dumps(&datos, true);
    Ok(Sha256::digest(texto.as_bytes()).iter().map(|b| format!("{b:02x}")).collect())
}

pub fn ruta_salida(db: &Db, rutas: &Rutas, p: &Periodo, extension: &str) -> Resultado<PathBuf> {
    let cfg = db.config()?;
    let fc = parse_fecha(Some(&p.fecha_corte)).ok_or_else(|| Error::interno("Fecha de corte inválida"))?;
    let carpeta = rutas.reportes_dir.join(p.anio.to_string()).join(format!("{:02}_{}", p.mes, F::mes_nombre(p.mes)));
    fs::create_dir_all(&carpeta)?;
    let corto = cfg.get("colegio_corto").cloned().unwrap_or_default();
    Ok(carpeta.join(format!("{}{extension}", F::nombre_archivo(fc, p.mes, &corto, p.version))))
}

/// Datos de la generación que se usan en la verificación posterior.
pub struct Extras {
    pub permitidas: HashMap<String, HashSet<String>>,
    pub formato_libre: HashMap<String, HashSet<String>>,
    pub altos_libres: HashMap<String, HashSet<i64>>,
    pub ultima_det: i64,
    pub detalle_vacio: bool,
    pub hojas_soporte: Vec<String>,
    /// hoja → (celda del total, total esperado).
    pub totales_soporte: Vec<(String, String, i64)>,
}

pub fn construir_trabajo(db: &Db, rutas: &Rutas, pid: i64, archivo: &Path) -> Resultado<(Value, Distribucion, Extras)> {
    let p = R::periodo(db, pid)?;
    let cfg = db.config()?;
    let q = R::cuadro(db, pid)?;
    let tablas = R::filas_detalle(db, pid)?;
    let dist = R::distribucion(&tablas);
    let fc = parse_fecha(Some(&p.fecha_corte)).ok_or_else(|| Error::interno("Fecha de corte inválida"))?;
    let c = |k: &str| cfg.get(k).cloned().unwrap_or_default();
    let encabezado = F::texto_encabezado(&c("colegio_nombre"), p.mes, fc);
    let (est, det) = (F::HOJA_EST, F::HOJA_DET);
    let mut esc: Vec<Value> = Vec::new();
    let mut permitidas: HashMap<String, HashSet<String>> =
        [(est.to_string(), HashSet::new()), (det.to_string(), HashSet::new())].into_iter().collect();
    let mut formato_libre: HashMap<String, HashSet<String>> = [(det.to_string(), HashSet::new())].into_iter().collect();
    let mut altos_libres: HashMap<String, HashSet<i64>> = [(det.to_string(), HashSet::new())].into_iter().collect();
    let mut ajustar = Vec::new();

    let mut escribir = |hoja: &str,
                        celda: String,
                        valor: Value,
                        texto: Option<bool>,
                        permitidas: &mut HashMap<String, HashSet<String>>| {
        esc.push(w(hoja, &celda, valor, texto));
        permitidas.entry(hoja.to_string()).or_default().insert(celda);
    };

    // Nota de Syscolegios (resaltada en amarillo en la plantilla): no va en el reporte entregado.
    for (hoja, rango) in F::NOTAS_SYSCOLEGIOS {
        let primera = rango.split(':').next().unwrap_or(rango).to_string();
        permitidas.entry(hoja.to_string()).or_default().insert(primera);
    }

    // Estadístico: encabezado, cuadro y firmas
    escribir(est, F::ENCABEZADO_EST.into(), json!(encabezado), Some(false), &mut permitidas);
    for (curso, cc) in &q.cursos {
        let fila = F::fila_curso(curso);
        // Instructivo A108: si el curso no existe se escribe 0
        escribir(est, format!("C{fila}"), json!(cc.c.unwrap_or(0)), None, &mut permitidas);
        for (i, col) in COLS[1..8].iter().enumerate() {
            let v = cc.resto[i];
            escribir(est, format!("{col}{fila}"), if v != 0 { json!(v) } else { Value::Null }, None, &mut permitidas);
        }
    }
    for (clave, celda) in F::FIRMAS_EST {
        let cfg_clave = match clave {
            "nombre_rector" => "rector_nombre",
            "nombre_secretaria" => "secretaria_nombre",
            "cargo_rector" => "rector_cargo",
            _ => "secretaria_cargo",
        };
        escribir(est, celda.into(), json!(c(cfg_clave)), None, &mut permitidas);
    }

    // Detalle novedades: solo las tablas con información (comentario A6 del formato)
    escribir(det, F::ENCABEZADO_DET.into(), json!(encabezado), Some(false), &mut permitidas);
    for (celda, plantilla_txt) in F::TITULOS_ANIO {
        let (col, fila) = celda.split_at(1);
        if let Some(f) = fila.parse::<i64>().ok().and_then(|f| dist.fila(f)) {
            escribir(
                det,
                format!("{col}{f}"),
                json!(plantilla_txt.replace("{anio}", &p.anio.to_string())),
                Some(false),
                &mut permitidas,
            );
        }
    }
    for t in &F::TABLAS {
        if !dist.existe(t.clave) {
            continue;
        }
        let filas = tablas.get(t.clave).map(Vec::as_slice).unwrap_or(&[]);
        let base = dist.primera_fila(t.clave).unwrap_or(0);
        let n = dist.filas_usadas(t.clave);
        for (i, f) in filas.iter().enumerate() {
            let r = base + i as i64;
            if n > t.cupos {
                // tabla con filas insertadas: se renumera el consecutivo
                escribir(det, format!("A{r}"), json!(i + 1), None, &mut permitidas);
            }
            let fecha = match parse_fecha(f.b.as_deref()) {
                Some(d) => json!(F::fecha_texto(d)),
                None => json!(f.b),
            };
            escribir(det, format!("B{r}"), fecha, Some(true), &mut permitidas);
            escribir(det, format!("C{r}"), json!(f.c), Some(true), &mut permitidas);
            escribir(det, format!("D{r}"), json!(f.d), Some(true), &mut permitidas);
            escribir(det, format!("E{r}"), json!(f.e), None, &mut permitidas);
            escribir(det, format!("F{r}"), json!(f.f), Some(true), &mut permitidas);
            escribir(det, format!("G{r}"), json!(f.g), None, &mut permitidas);
            escribir(det, format!("H{r}"), json!(f.h), None, &mut permitidas);
        }
        // Textos completos: ajuste de texto y alto de fila según el contenido
        let filas_tabla: Vec<i64> = (base..base + n).collect();
        ajustar.push(json!({"hoja": det, "rango": format!("B{base}:H{}", base + n - 1), "filas": filas_tabla}));
        if let Some(a) = altos_libres.get_mut(det) {
            a.extend(&filas_tabla);
        }
        if let Some(fl) = formato_libre.get_mut(det) {
            for r in &filas_tabla {
                for col in ["B", "C", "D", "E", "F", "G", "H"] {
                    fl.insert(format!("{col}{r}"));
                }
            }
        }
    }
    for (clave, celda) in F::FIRMAS_DET {
        let (col, fila) = celda.split_at(1);
        let cfg_clave = match clave {
            "nombre_rector" => "rector_nombre",
            "nombre_secretaria" => "secretaria_nombre",
            "cargo_rector" => "rector_cargo",
            _ => "secretaria_cargo",
        };
        let f = fila.parse::<i64>().ok().and_then(|f| dist.fila(f)).map_or_else(|| "None".into(), |f| f.to_string());
        escribir(det, format!("{col}{f}"), json!(c(cfg_clave)), None, &mut permitidas);
    }
    permitidas.entry(det.to_string()).or_default().insert(F::PAGINA_DET.into());
    let ultima_det = dist.fila(F::FILA_ULTIMA_DET).unwrap_or(F::FILA_ULTIMA_DET);

    let mut trabajo = json!({
        "archivo": archivo.to_string_lossy(),
        "limpiar": F::NOTAS_SYSCOLEGIOS.iter().map(|(h, r)| json!({"hoja": h, "rango": r})).collect::<Vec<_>>(),
        "eliminar": dist.eliminaciones.iter().map(|(a, b)| json!({"hoja": det, "desde": a, "hasta": b})).collect::<Vec<_>>(),
        "insertar": dist.inserciones.iter().map(|(f, k)| json!({"hoja": det, "fila": f, "cantidad": k})).collect::<Vec<_>>(),
        "escribir": esc,
        // Reporte en blanco y negro (la plantilla trae resaltados en amarillo, verde y textos en color)
        "sin_color": [{"hoja": est, "rango": "A1:K55"}, {"hoja": det, "rango": format!("A1:K{ultima_det}")}],
        "ajustar": ajustar,
        // Estadístico en una sola hoja con firmas; Detalle ajustado al ancho de la hoja (vertical)
        "impresion": [
            {"hoja": est, "area": F::AREA_IMPRESION_EST, "ancho": 1, "alto": 1},
            {"hoja": det, "area": format!("$A$1:$H${ultima_det}"), "ancho": 1, "alto": 0},
        ],
        "paginas": {"hoja": det, "celda": F::PAGINA_DET, "plantilla": "Página 1 de {N}"},
        "leer": [{"clave": "cuadro", "hoja": est, "rango": "C6:K47"}],
        "guardar": true,
    });
    let mut extras = Extras {
        permitidas,
        formato_libre,
        altos_libres,
        ultima_det,
        detalle_vacio: !F::TABLAS.iter().any(|t| dist.existe(t.clave)),
        hojas_soporte: Vec::new(),
        totales_soporte: Vec::new(),
    };

    // Hojas de soporte desde el listado de Syscolegios (ADR-001): Conteo, Género y Edad
    if let Some(datos) = SY::datos_soporte(db, pid)? {
        let textos =
            Textos { titulo: encabezado.clone(), version: F::VERSION_FORMATO.into(), codigo: F::CODIGO_FORMATO.into() };
        let hojas = soportes::construir(rutas, &datos, &textos, &cfg)?;
        if let Some(obj) = trabajo.as_object_mut() {
            obj.insert("hojas_nuevas".into(), Value::Array(hojas.iter().map(|h| h.spec.clone()).collect()));
        }
        extras.hojas_soporte = hojas.iter().map(|h| h.nombre.to_string()).collect();
        let esperado = |nombre: &str| -> i64 {
            match nombre {
                "Conteo" => datos.total,
                "Genero" => datos.genero.as_ref().map_or(0, |g| g.iter().map(|(_, m, h)| m + h).sum()),
                _ => datos.edad.as_ref().map_or(0, |e| e.iter().map(|(_, v)| v.iter().sum::<i64>()).sum()),
            }
        };
        extras.totales_soporte =
            hojas.iter().map(|h| (h.nombre.to_string(), h.celda_total.clone(), esperado(h.nombre))).collect();
    }
    Ok((trabajo, dist, extras))
}

fn texto_valor(v: &Valor) -> String {
    match v {
        Valor::Vacio => String::new(),
        otro => otro.to_string(),
    }
}

/// Verificaciones posteriores sobre el archivo ya generado. Devuelve los fallos.
pub fn verificar_archivo(
    db: &Db,
    rutas: &Rutas,
    pid: i64,
    archivo: &Path,
    dist: &Distribucion,
    extras: &Extras,
    lecturas: &Value,
) -> Resultado<Vec<Item>> {
    let q = R::cuadro(db, pid)?;
    let mut fallos: Vec<Item> = Vec::new();
    let mut f = |codigo: &'static str,
                 hoja: &str,
                 celda: String,
                 campo: String,
                 valor: String,
                 regla: String,
                 correccion: &str| {
        fallos.push(item(ERROR, codigo, hoja, celda, campo, valor, regla, correccion, Ref::ninguna()));
    };
    let no_entregado = "Informe este caso: el archivo no se entregó.";

    // 1) Excel recalculó las fórmulas oficiales y coinciden con el cálculo de la herramienta (V01, V02)
    let vacio = Vec::new();
    let filas = lecturas.get("cuadro").and_then(Value::as_array).unwrap_or(&vacio);
    let cursos: Vec<&str> = F::CURSOS.iter().copied().chain(["TOTAL"]).collect();
    for (idx, curso) in cursos.iter().enumerate() {
        let valores = filas.get(idx).and_then(Value::as_array).unwrap_or(&vacio);
        for (j, col) in COLS.iter().enumerate() {
            let real = match valores.get(j) {
                Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0).trunc() as i64,
                Some(Value::Bool(b)) => i64::from(*b),
                Some(Value::String(s)) if !s.is_empty() => crate::nucleo::texto::int_texto(s)
                    .ok_or_else(|| Error::negocio(format!("invalid literal for int() with base 10: '{s}'")))?,
                _ => 0,
            };
            let esperado = if *curso == "TOTAL" { q.total.col(col) } else { q.cursos[*curso].col(col) };
            if real != esperado {
                f(
                    "V01",
                    F::HOJA_EST,
                    format!("{col}{}", 6 + idx),
                    format!("{} {curso}", F::nombre_columna(col)),
                    real.to_string(),
                    "El valor calculado por Excel no coincide con el cálculo de la herramienta.".into(),
                    no_entregado,
                );
            }
        }
    }

    let libro = Libro::abrir(archivo)?;
    let est = libro.hoja(F::HOJA_EST)?;
    let det = libro.hoja(F::HOJA_DET)?;

    // 2) Sin XXX ni textos guía pendientes (V12) y encabezados iguales (V13)
    let guia = F::TEXTO_GUIA_NOMBRE.to_lowercase();
    for ws in [&est, &det] {
        for txt in textos(ws) {
            let (coordenada, txt) = txt;
            let limpio = crate::nucleo::texto::recortar(txt);
            if txt.to_uppercase().contains("XXX")
                || txt.to_lowercase().contains(&guia)
                || matches!(limpio, "Rector(a)" | "Rector (a)" | "Secretaria(o) Académica(o)" | "(DD-MM-AAAA)")
                || txt.contains("(DD-MM-AAAA)")
                || txt.contains("se genera directamente desde Syscolegios")
            {
                f(
                    "V12",
                    &ws.nombre,
                    coordenada,
                    "Texto pendiente".into(),
                    txt.replace('\n', " / "),
                    "No deben quedar XXX, textos guía ni la nota de Syscolegios.".into(),
                    "Complete la configuración o los datos.",
                );
            }
        }
    }
    let (enc_est, enc_det) = (est.valor(F::ENCABEZADO_EST), det.valor(F::ENCABEZADO_DET));
    if !enc_est.igual(&enc_det) {
        f(
            "V13",
            F::HOJA_DET,
            F::ENCABEZADO_DET.into(),
            "Encabezado".into(),
            texto_valor(&enc_det),
            "El encabezado del detalle debe ser igual al del estadístico.".into(),
            "Informe este caso.",
        );
    }

    // 3) El detalle del archivo cuadra con el cuadro del archivo (V07), leído del propio Excel
    let cols_det = ["D", "E", "F", "G", "H", "J"];
    let mut conteos: HashMap<&str, [i64; 6]> = F::CURSOS.iter().map(|c| (*c, [0; 6])).collect();
    let pos = |col: &str| cols_det.iter().position(|c| *c == col).unwrap_or(0);
    static INGRESA: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"ingresa a (\S+)").ok());
    for t in &F::TABLAS {
        if !dist.existe(t.clave) {
            continue;
        }
        let base = dist.primera_fila(t.clave).unwrap_or(0);
        let col_tabla = match t.clave {
            "ingreso" => Some("F"),
            "retiro" => Some("G"),
            "desercion" => Some("H"),
            "repitente" => Some("E"),
            "pendiente" => Some("D"),
            _ => None,
        };
        for i in 0..dist.filas_usadas(t.clave) {
            let r = base + i;
            let curso_v = det.valor(&format!("D{r}"));
            let curso = match &curso_v {
                Valor::Vacio => continue,
                Valor::Texto(s) if s.is_empty() => continue,
                Valor::Texto(s) => Some(s.as_str()),
                _ => None, // un número no es un curso del cuadro
            };
            if let (Some(col), Some(cu)) = (col_tabla, curso) {
                if let Some(c) = conteos.get_mut(cu) {
                    c[pos(col)] += 1;
                }
            } else if t.clave == "cambio" {
                let g = det.valor(&format!("G{r}"));
                let g = match &g {
                    Valor::Vacio => String::new(),
                    otro => otro.to_string(),
                };
                if let Some(c) = curso.and_then(|cu| conteos.get_mut(cu)) {
                    c[5] -= 1;
                }
                if let Some(destino) = INGRESA.as_ref().and_then(|re| re.captures(&g)).and_then(|m| m.get(1))
                    && let Some(c) = conteos.get_mut(destino.as_str())
                {
                    c[5] += 1;
                }
            }
        }
    }
    for curso in F::CURSOS {
        let fila = F::fila_curso(curso);
        for col in cols_det {
            let celda = format!("{col}{fila}");
            let v = est.valor(&celda);
            let en_cuadro = v
                .entero_o_cero()
                .ok_or_else(|| Error::negocio(format!("invalid literal for int() with base 10: '{v}'")))?;
            let en_detalle = conteos[curso][pos(col)];
            if en_cuadro != en_detalle {
                f(
                    "V07",
                    F::HOJA_EST,
                    celda,
                    format!("{} {curso}", F::nombre_columna(col)),
                    en_cuadro.to_string(),
                    format!("El detalle del archivo tiene {en_detalle} registro(s) y el cuadro {en_cuadro}."),
                    no_entregado,
                );
            }
        }
    }

    // 4) Blanco y negro (V25): sin rellenos ni letras de color en lo que se imprime
    for (ws, ultima) in [(&est, 55i64), (&det, extras.ultima_det)] {
        for r in 1..=ultima.max(0) as u32 {
            for c in 1..=11u32 {
                let xf = match ws.vista(r, c) {
                    Vista::Celda(cel) => Some(cel.estilo),
                    _ => None,
                };
                let x = xf.map(|i| libro.estilos.xf(i)).unwrap_or_default();
                let relleno = libro.estilos.relleno(x.relleno).color_visible();
                let letra = color_visible(libro.estilos.fuente(x.fuente).color.as_ref());
                if let Some(color) = relleno.or(letra) {
                    f(
                        "V25",
                        &ws.nombre,
                        crate::xlsx::coord::nombre(r, c),
                        "Color".into(),
                        color,
                        "El reporte se entrega sin colores.".into(),
                        no_entregado,
                    );
                    break;
                }
            }
        }
    }

    // 5) Impresión (V26): Estadístico en una sola página con firmas; Detalle ajustado al ancho, vertical
    let area_det = format!("$A$1:$H${}", extras.ultima_det);
    for (ws, area, alto) in [(&est, F::AREA_IMPRESION_EST, 1i64), (&det, area_det.as_str(), 0)] {
        let mut problemas = Vec::new();
        let actual = ws.area_impresion.clone().unwrap_or_default();
        if actual.replace('\'', "").rsplit('!').next().unwrap_or("") != area {
            problemas.push(format!("área {}", ws.area_impresion.clone().unwrap_or_else(|| "None".into())));
        }
        if !ws.ajuste_a_pagina {
            problemas.push("sin ajuste a página".into());
        }
        let cfg = |k: &str| ws.config_pagina.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        let leer = |k: &str| cfg(k).and_then(|v| v.parse::<f64>().ok()).map(|x| x as i64);
        let (fw, fh) = (leer("fitToWidth"), leer("fitToHeight"));
        // `int(x or defecto)`: ausente o 0 toma el valor por defecto
        let o = |v: Option<i64>, defecto: i64| v.filter(|x| *x != 0).unwrap_or(defecto);
        if o(fw, 1) != 1 || (alto != 0 && o(fh, 1) != alto) || (alto == 0 && o(fh, 0) != 0) {
            let t = |v: Option<i64>| v.map_or_else(|| "None".into(), |x| x.to_string());
            problemas.push(format!("ajuste {}×{}", t(fw), t(fh)));
        }
        if let Some(o) = cfg("orientation")
            && o != "portrait"
        {
            problemas.push(format!("orientación {o}"));
        }
        if !problemas.is_empty() {
            f(
                "V26",
                &ws.nombre,
                "-".into(),
                "Impresión".into(),
                problemas.join("; "),
                "La hoja debe imprimirse vertical, ajustada al ancho (Estadístico en una sola página).".into(),
                no_entregado,
            );
        }
    }

    // 6) Hojas de soporte (V33): los totales calculados por Excel coinciden con el listado de Syscolegios
    for (hoja, celda, esperado) in &extras.totales_soporte {
        let real =
            if libro.nombres().contains(hoja) { libro.hoja(hoja)?.valor_crudo(celda, true) } else { Valor::Vacio };
        let n = real
            .entero_o_cero()
            .ok_or_else(|| Error::negocio(format!("invalid literal for int() with base 10: '{real}'")))?;
        if n != *esperado {
            f(
                "V33",
                hoja,
                celda.clone(),
                "Total de la hoja de soporte".into(),
                texto_valor(&real),
                format!("El total debe ser {esperado} según el listado de Syscolegios."),
                no_entregado,
            );
        }
    }

    // 7) Formato idéntico al oficial (V24) y fórmulas intactas (V03)
    let opciones = Opciones {
        distribuciones: [(F::HOJA_DET.to_string(), dist)].into_iter().collect(),
        permitidas: extras.permitidas.clone(),
        sin_color: [F::HOJA_EST.to_string(), F::HOJA_DET.to_string()].into_iter().collect(),
        formato_libre: extras.formato_libre.clone(),
        altos_libres: extras.altos_libres.clone(),
        impresion_libre: [F::HOJA_EST.to_string(), F::HOJA_DET.to_string()].into_iter().collect(),
    };
    for d in fidelidad::comparar(&Libro::abrir(&rutas.plantilla_limpia)?, &libro, &opciones)? {
        let codigo = if d.aspecto.contains("fórmula") { "V03" } else { "V24" };
        f(
            codigo,
            &d.hoja,
            d.celda,
            d.aspecto,
            d.encontrado,
            format!("El formato oficial cambió. Esperado: {}", d.esperado),
            no_entregado,
        );
    }
    Ok(fallos)
}

/// (celda, texto) de las celdas con texto, fila por fila.
fn textos(ws: &Hoja) -> Vec<(String, &str)> {
    ws.celdas
        .iter()
        .filter(|((r, c), _)| matches!(ws.vista(*r, *c), Vista::Celda(_)))
        .filter_map(|((r, c), cel)| cel.valor.texto().map(|t| (crate::xlsx::coord::nombre(*r, *c), t)))
        .collect()
}

/// Genera el Excel de la versión en curso (el PDF se genera al cerrar el período).
pub fn generar(db: &Db, rutas: &Rutas, listas: &Listas, pid: i64) -> Resultado<Value> {
    let p = R::periodo(db, pid)?;
    if p.estado != "borrador" {
        return Ok(
            json!({"ok": false, "mensaje": "Esta versión ya fue enviada. Si piden ajustes, use «Registrar ajustes solicitados»."}),
        );
    }
    let errores: Vec<Item> = V::validar(db, pid, listas)?.into_iter().filter(|v| v.severidad == ERROR).collect();
    if !errores.is_empty() {
        return Ok(json!({
            "ok": false,
            "mensaje": format!("Hay {} error(es) por corregir antes de generar.", errores.len()),
            "validaciones": errores,
        }));
    }
    preparar(rutas, false)?;
    let destino = ruta_salida(db, rutas, &p, ".xlsx")?;
    let nombre = destino.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = destino.with_file_name(format!("~tmp_{nombre}"));
    fs::copy(&rutas.plantilla_limpia, &tmp)?;
    let resultado = (|| -> Resultado<Result<(Value, Distribucion, Extras), Value>> {
        let (trabajo, dist, extras) = construir_trabajo(db, rutas, pid, &tmp)?;
        let res = com::ejecutar(&trabajo)?;
        let lecturas = res.get("lecturas").cloned().unwrap_or(Value::Null);
        let fallos = verificar_archivo(db, rutas, pid, &tmp, &dist, &extras, &lecturas)?;
        if !fallos.is_empty() {
            return Ok(Err(json!({
                "ok": false,
                "mensaje": "El archivo generado no superó las verificaciones y no se entregó.",
                "validaciones": fallos,
            })));
        }
        fs::rename(&tmp, &destino)?;
        Ok(Ok((res, dist, extras)))
    })();
    let _ = fs::remove_file(&tmp);
    let (res, dist, extras) = match resultado? {
        Ok(x) => x,
        Err(respuesta) => return Ok(respuesta),
    };

    let huella = huella_datos(db, pid)?;
    let resultado = json!({
        "paginas_detalle": res.get("paginas").cloned().unwrap_or(Value::Null),
        "paginas_estadistico": res.get("paginas_por_hoja").and_then(|p| p.get(F::HOJA_EST)).cloned().unwrap_or(Value::Null),
        "filas_insertadas": dist.inserciones.iter().map(|(_, k)| k).sum::<i64>(),
        "tablas_detalle": F::TABLAS.iter().filter(|t| dist.existe(t.clave)).map(|t| t.titulo).collect::<Vec<_>>(),
        "hojas_soporte": extras.hojas_soporte,
        "detalle_vacio": extras.detalle_vacio,
        "avisos": res.get("avisos").filter(|a| !a.is_null()).cloned().unwrap_or(json!([])),
        "verificaciones": [
            "Fórmulas oficiales intactas y recalculadas por Excel (K6:K47, C47:J47).",
            "Totales de Excel = cálculo de la herramienta en los 41 cursos.",
            "Detalle novedades del archivo cuadra con las columnas D, E, F, G, H y J del cuadro.",
            "Solo las tablas del detalle con información; textos completos (ajuste de texto y alto de fila).",
            "Sin XXX, textos guía ni nota de Syscolegios; encabezados de ambas hojas iguales.",
            "Sin colores: rellenos y letras en blanco y negro.",
            "Impresión vertical: Estadístico en una sola página con firmas; Detalle ajustado al ancho.",
            "Formato oficial conservado: fuentes, bordes, combinadas, anchos, comentarios, listas, imágenes y encabezado/pie.",
        ],
    });
    let archivo_rel = rutas.relativa_a_reportes(&destino)?;
    db.ejecutar(
        "INSERT INTO generacion (periodo_id, version, fecha, archivo, pdf, sha256, huella_datos, resultado) VALUES (?,?,?,?,?,?,?,?)",
        (pid, p.version, ahora(), &archivo_rel, None::<String>, sha256(&destino)?, huella, json_py::dumps(&resultado, false)),
    )?;
    db.auditar("generar", Some(pid), Some(&json!({"archivo": archivo_rel, "version": p.version})))?;
    let mut salida = Map::new();
    salida.insert("ok".into(), json!(true));
    salida.insert("archivo".into(), json!(archivo_rel));
    if let Value::Object(m) = resultado {
        salida.extend(m);
    }
    Ok(Value::Object(salida))
}

/// PDF del Excel ya enviado y aprobado (se usa al cerrar el período). Si no hubo novedades, solo se
/// incluye el cuadro estadístico (Instructivo A21).
pub fn exportar_pdf(
    rutas: &Rutas,
    archivo_rel: &str,
    detalle_vacio: bool,
    hojas_soporte: &[String],
) -> Resultado<String> {
    let xlsx = rutas.reportes_dir.join(archivo_rel);
    let pdf = xlsx.with_extension("pdf");
    let nombre = pdf.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = pdf.with_file_name(format!("~tmp_{nombre}"));
    // Orden del Instructivo (A109): Estadístico, Detalle, Syscolegios conteo, género y edad
    let mut hojas: Vec<String> =
        if detalle_vacio { vec![F::HOJA_EST.into()] } else { vec![F::HOJA_EST.into(), F::HOJA_DET.into()] };
    hojas.extend(hojas_soporte.iter().cloned());
    let r = com::ejecutar(&json!({
        "archivo": xlsx.to_string_lossy(), "guardar": false,
        "pdf": {"ruta": tmp.to_string_lossy(), "hojas": hojas},
    }))
    .and_then(|_| fs::rename(&tmp, &pdf).map_err(Error::from));
    let _ = fs::remove_file(&tmp);
    r?;
    rutas.relativa_a_reportes(&pdf)
}
