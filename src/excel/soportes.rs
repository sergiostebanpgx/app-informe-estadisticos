//! Hojas de soporte del reporte (Instructivo A108-A109): Syscolegios conteo por curso, género por grado
//! y edad por grado (ADR-001).
//!
//! Se construyen desde el listado de Syscolegios del período, con el MISMO encabezado del F-COL-31 hecho
//! en celdas (colegio, mes, fecha, versión, código y logos del formato) y las firmas, en una página vertical.

use std::fs;
use std::path::Path;

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use crate::dominio::conciliacion::DatosSoporte;
use crate::dominio::formato as F;
use crate::nucleo::db::Config;
use crate::nucleo::texto::repr_float;
use crate::nucleo::{Error, Resultado, Rutas};
use crate::xlsx::Libro;
use crate::xlsx::coord::letra;
use crate::xlsx::dom::{self, NS_A, NS_PKG_REL, NS_REL, NS_XDR};

/// Mismos nombres de hoja que usa el colegio.
pub const NOMBRES: [&str; 3] = ["Conteo", "Genero", "Edad"];
const EMU_POR_PUNTO: f64 = 12700.0;

/// Logo: archivo de imagen y tamaño en puntos.
#[derive(Debug, Clone)]
pub struct Logo {
    pub archivo: String,
    pub ancho: f64,
    pub alto: f64,
}

/// Extrae una sola vez los logos del encabezado del formato oficial (Alianza Educativa y escudo SED).
pub fn logos_formato(rutas: &Rutas) -> Resultado<IndexMap<String, Logo>> {
    let carpeta = rutas.plantilla_dir.join("logos");
    let info = carpeta.join("logos.txt");
    if info.exists() {
        let mut datos = IndexMap::new();
        for linea in crate::nucleo::texto::lineas(&fs::read_to_string(&info)?) {
            let partes: Vec<&str> = linea.split('|').collect();
            let [clave, archivo, ancho, alto] = partes[..] else {
                return Err(Error::negocio(format!("not enough values to unpack (expected 4, got {})", partes.len())));
            };
            let num = |s: &str| {
                s.trim().parse::<f64>().map_err(|_| Error::negocio(format!("could not convert string to float: '{s}'")))
            };
            datos.insert(
                clave.to_string(),
                Logo {
                    archivo: carpeta.join(archivo).to_string_lossy().into_owned(),
                    ancho: num(ancho)?,
                    alto: num(alto)?,
                },
            );
        }
        return Ok(datos);
    }
    fs::create_dir_all(&carpeta)?;
    let libro = Libro::abrir(&rutas.plantilla_original()?)?;
    let dibujo = dom::leer(libro.parte("xl/drawings/drawing1.xml").ok_or_else(|| Error::interno("drawing1.xml"))?)?;
    let rels = dom::leer(libro.parte("xl/drawings/_rels/drawing1.xml.rels").unwrap_or(b"<Relationships/>"))?;
    let destino: IndexMap<&str, &str> =
        rels.hijos_de(NS_PKG_REL, "Relationship").filter_map(|r| Some((r.attr("Id")?, r.attr("Target")?))).collect();
    let mut datos = IndexMap::new();
    for ancla in &dibujo.hijos {
        let col = ancla.hijo(NS_XDR, "from").and_then(|f| f.hijo(NS_XDR, "col"));
        let ext = ancla.hijo(NS_XDR, "ext");
        let blip = ancla.descendientes(NS_A, "blip").into_iter().next();
        let (Some(col), Some(ext), Some(blip)) = (col, ext, blip) else { continue };
        let clave = if col.texto.trim().parse::<i64>().unwrap_or(0) < 5 { "logo" } else { "escudo" };
        let Some(objetivo) = blip.attr_ns(NS_REL, "embed").and_then(|id| destino.get(id)) else { continue };
        let nombre = Path::new(objetivo).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes =
            libro.parte(&format!("xl/media/{nombre}")).ok_or_else(|| Error::interno(format!("xl/media/{nombre}")))?;
        fs::write(carpeta.join(&nombre), bytes)?;
        let num = |k: &str| ext.attr(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        datos.insert(
            clave.to_string(),
            Logo {
                archivo: carpeta.join(&nombre).to_string_lossy().into_owned(),
                ancho: num("cx") / EMU_POR_PUNTO,
                alto: num("cy") / EMU_POR_PUNTO,
            },
        );
    }
    let texto: Vec<String> = datos
        .iter()
        .map(|(k, v)| {
            let nombre =
                Path::new(&v.archivo).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            format!("{k}|{nombre}|{}|{}", repr_float(v.ancho), repr_float(v.alto))
        })
        .collect();
    fs::write(info, texto.join("\n"))?;
    Ok(datos)
}

/// Especificación de una hoja de soporte para el motor de Excel, con la celda de su total.
pub struct HojaSoporte {
    pub nombre: &'static str,
    pub spec: Value,
    pub celda_total: String,
}

type Celdas = Vec<Value>;

fn obj(pares: &[(&str, Value)]) -> Value {
    let mut m = Map::new();
    for (k, v) in pares {
        m.insert((*k).to_string(), v.clone());
    }
    Value::Object(m)
}

/// Encabezado F-COL-31 en celdas: logo | colegio-mes-fecha | escudo | versión / código / página.
fn encabezado(celdas: &mut Celdas, rangos: &IndexMap<&str, String>, textos: &Textos) {
    let r = |k: &str| json!(rangos.get(k).cloned().unwrap_or_default());
    celdas.push(obj(&[("rango", r("logo")), ("combinar", json!(true)), ("borde", json!(true))]));
    celdas.push(obj(&[
        ("rango", r("titulo")),
        ("combinar", json!(true)),
        ("borde", json!(true)),
        ("negrita", json!(true)),
        ("tam", json!(10)),
        ("ajustar", json!(true)),
        ("valor", json!(textos.titulo)),
    ]));
    celdas.push(obj(&[("rango", r("escudo")), ("combinar", json!(true)), ("borde", json!(true))]));
    for (k, v) in
        [("version", textos.version.as_str()), ("codigo", textos.codigo.as_str()), ("pagina", "Página 1 de 1")]
    {
        celdas.push(obj(&[
            ("rango", r(k)),
            ("combinar", json!(true)),
            ("borde", json!(true)),
            ("negrita", json!(true)),
            ("tam", json!(9)),
            ("valor", json!(v)),
        ]));
    }
}

/// Firmas como en el Estadístico: línea, nombre y cargo de Rectoría y Secretaría Académica.
fn firmas(celdas: &mut Celdas, fila: u32, izq: (&str, &str), der: (&str, &str), cfg: &Config) {
    let c = |k: &str| json!(cfg.get(k).cloned().unwrap_or_default());
    for ((a, b), nombre, cargo) in
        [(izq, c("rector_nombre"), c("rector_cargo")), (der, c("secretaria_nombre"), c("secretaria_cargo"))]
    {
        celdas.push(obj(&[
            ("rango", json!(format!("{a}{fila}:{b}{fila}"))),
            ("combinar", json!(true)),
            ("linea_abajo", json!(true)),
        ]));
        celdas.push(obj(&[
            ("rango", json!(format!("{a}{}:{b}{}", fila + 1, fila + 1))),
            ("combinar", json!(true)),
            ("valor", nombre),
            ("alinear", json!("izquierda")),
            ("tam", json!(11)),
        ]));
        celdas.push(obj(&[
            ("rango", json!(format!("{a}{}:{b}{}", fila + 2, fila + 2))),
            ("combinar", json!(true)),
            ("valor", cargo),
            ("alinear", json!("izquierda")),
            ("tam", json!(11)),
            ("negrita", json!(true)),
        ]));
    }
}

pub struct Textos {
    pub titulo: String,
    pub version: String,
    pub codigo: String,
}

#[expect(clippy::too_many_arguments, reason = "misma especificación de hoja que la versión anterior")]
fn hoja(
    nombre: &str,
    despues_de: &str,
    anchos: Value,
    rangos: &IndexMap<&str, String>,
    textos: &Textos,
    logos: &IndexMap<String, Logo>,
    cuerpo: Celdas,
    ultima_col: &str,
    ultima_fila: u32,
    altos: Vec<Value>,
) -> Value {
    let mut celdas = Vec::new();
    encabezado(&mut celdas, rangos, textos);
    celdas.extend(cuerpo);
    let spec_logos: Vec<Value> = ["logo", "escudo"]
        .iter()
        .filter_map(|k| {
            logos.get(*k).map(|l| {
                json!({"archivo": l.archivo, "ancho": l.ancho, "alto": l.alto, "rango": rangos.get(k).cloned().unwrap_or_default()})
            })
        })
        .collect();
    let mut todos_altos = vec![json!([1, 22.5]), json!([2, 22.5]), json!([3, 22.5])];
    todos_altos.extend(altos);
    obj(&[
        ("nombre", json!(nombre)),
        ("despues_de", json!(despues_de)),
        ("anchos", anchos),
        ("altos", Value::Array(todos_altos)),
        ("celdas", Value::Array(celdas)),
        ("logos", Value::Array(spec_logos)),
        ("area", json!(format!("$A$1:${ultima_col}${ultima_fila}"))),
    ])
}

fn anchos_est() -> Value {
    json!([
        ["A", 1.27],
        ["B", 11.54],
        ["C", 11.09],
        ["D", 11.09],
        ["E", 11.09],
        ["F", 11.45],
        ["G", 11.09],
        ["H", 11.09],
        ["I", 12.73],
        ["J", 12.73],
        ["K", 7.27]
    ])
}

fn rangos_est() -> IndexMap<&'static str, String> {
    [
        ("logo", "B1:C3"),
        ("titulo", "D1:H3"),
        ("escudo", "I1:I3"),
        ("version", "J1:K1"),
        ("codigo", "J2:K2"),
        ("pagina", "J3:K3"),
    ]
    .into_iter()
    .map(|(k, v)| (k, v.to_string()))
    .collect()
}

fn titulo(celdas: &mut Celdas, fila: u32, cols: (&str, &str), texto: &str, fuente: &str) {
    let (a, b) = cols;
    celdas.push(obj(&[
        ("rango", json!(format!("{a}{fila}:{b}{fila}"))),
        ("combinar", json!(true)),
        ("negrita", json!(true)),
        ("tam", json!(11)),
        ("valor", json!(texto)),
    ]));
    celdas.push(obj(&[
        ("rango", json!(format!("{a}{}:{b}{}", fila + 1, fila + 1))),
        ("combinar", json!(true)),
        ("tam", json!(8)),
        ("cursiva", json!(true)),
        ("valor", json!(fuente)),
    ]));
}

fn celda_borde(rango: String, valor: Value, negrita: bool) -> Value {
    obj(&[
        ("rango", json!(rango)),
        ("combinar", json!(true)),
        ("borde", json!(true)),
        ("negrita", json!(negrita)),
        ("valor", valor),
    ])
}

/// Especificaciones de las tres hojas para el motor de Excel.
pub fn construir(rutas: &Rutas, datos: &DatosSoporte, textos: &Textos, cfg: &Config) -> Resultado<Vec<HojaSoporte>> {
    let logos = logos_formato(rutas)?;
    let fuente = format!(
        "Fuente: Syscolegios · Listado general de estudiantes{}",
        match &datos.fecha_generacion {
            Some(f) if !f.is_empty() => format!(" generado el {f}"),
            _ => String::new(),
        }
    );
    let mut hojas = Vec::new();

    // ---- Conteo por curso
    let mut cuerpo = Vec::new();
    let fila0 = 5;
    titulo(&mut cuerpo, fila0, ("B", "K"), "REPORTE SYSCOLEGIOS · CONTEO DE ESTUDIANTES POR CURSO", &fuente);
    let h = fila0 + 3;
    // Activos + no legalizados (antiguos pendientes por formalizar, columna D del cuadro) = TOTAL del curso
    let cols: Vec<(&str, &str, &str)> = if datos.con_pendientes {
        vec![
            ("CURSO", "B", "C"),
            ("ACTIVOS", "D", "E"),
            ("NO LEGALIZADOS (ANTIGUOS PENDIENTES)", "F", "H"),
            ("TOTAL", "I", "K"),
        ]
    } else {
        vec![("CURSO", "D", "F"), ("ESTUDIANTES", "G", "H")]
    };
    for (t, a, b) in &cols {
        cuerpo.push(obj(&[
            ("rango", json!(format!("{a}{h}:{b}{h}"))),
            ("combinar", json!(true)),
            ("borde", json!(true)),
            ("negrita", json!(true)),
            ("ajustar", json!(true)),
            ("valor", json!(t)),
        ]));
    }
    let mut r = h;
    for (curso, activos, pend) in &datos.conteo {
        r += 1;
        let fila: Vec<Value> = if cols.len() == 4 {
            vec![json!(curso), json!(activos), json!(pend), json!(format!("={}{r}+{}{r}", cols[1].1, cols[2].1))]
        } else {
            vec![json!(curso), json!(activos + pend)]
        };
        for ((t, a, b), v) in cols.iter().zip(fila) {
            cuerpo.push(obj(&[
                ("rango", json!(format!("{a}{r}:{b}{r}"))),
                ("combinar", json!(true)),
                ("borde", json!(true)),
                ("valor", v),
                ("negrita", json!(matches!(*t, "CURSO" | "TOTAL"))),
                ("texto", json!(*t == "CURSO")),
            ]));
        }
    }
    r += 1;
    cuerpo.push(obj(&[
        ("rango", json!(format!("{}{r}:{}{r}", cols[0].1, cols[0].2))),
        ("combinar", json!(true)),
        ("borde", json!(true)),
        ("negrita", json!(true)),
        ("valor", json!("TOTAL")),
    ]));
    for (_, a, b) in &cols[1..] {
        cuerpo.push(celda_borde(format!("{a}{r}:{b}{r}"), json!(format!("=SUM({a}{}:{a}{})", h + 1, r - 1)), true));
    }
    let total_conteo = format!("{}{r}", cols[cols.len() - 1].1);
    let fila_firmas = r + 5;
    firmas(&mut cuerpo, fila_firmas, ("B", "E"), ("H", "K"), cfg);
    let rangos = rangos_est();
    hojas.push(HojaSoporte {
        nombre: "Conteo",
        spec: hoja(
            "Conteo",
            F::HOJA_DET,
            anchos_est(),
            &rangos,
            textos,
            &logos,
            cuerpo,
            "K",
            fila_firmas + 2,
            vec![json!([h, 30])],
        ),
        celda_total: total_conteo,
    });
    let mut anterior = "Conteo";

    // ---- Género por grado (solo si el listado trae el género)
    if let Some(genero) = datos.genero.as_ref().filter(|g| !g.is_empty()) {
        let mut cuerpo = Vec::new();
        titulo(&mut cuerpo, fila0, ("B", "K"), "REPORTE SYSCOLEGIOS · ESTUDIANTES POR GÉNERO Y GRADO", &fuente);
        let cols = [("GRADO", "B", "D"), ("MUJERES", "E", "F"), ("HOMBRES", "G", "H"), ("TOTAL", "I", "K")];
        for (t, a, b) in cols {
            cuerpo.push(celda_borde(format!("{a}{h}:{b}{h}"), json!(t), true));
        }
        let mut r = h;
        for (g, muj, hom) in genero {
            r += 1;
            cuerpo.push(obj(&[
                ("rango", json!(format!("B{r}:D{r}"))),
                ("combinar", json!(true)),
                ("borde", json!(true)),
                ("negrita", json!(true)),
                ("valor", json!(g)),
                ("alinear", json!("izquierda")),
            ]));
            cuerpo.push(obj(&[
                ("rango", json!(format!("E{r}:F{r}"))),
                ("combinar", json!(true)),
                ("borde", json!(true)),
                ("valor", json!(muj)),
            ]));
            cuerpo.push(obj(&[
                ("rango", json!(format!("G{r}:H{r}"))),
                ("combinar", json!(true)),
                ("borde", json!(true)),
                ("valor", json!(hom)),
            ]));
            cuerpo.push(celda_borde(format!("I{r}:K{r}"), json!(format!("=E{r}+G{r}")), true));
        }
        r += 1;
        cuerpo.push(celda_borde(format!("B{r}:D{r}"), json!("TOTAL"), true));
        for (_, a, b) in &cols[1..] {
            cuerpo.push(celda_borde(format!("{a}{r}:{b}{r}"), json!(format!("=SUM({a}{}:{a}{})", h + 1, r - 1)), true));
        }
        let fila_firmas = r + 5;
        firmas(&mut cuerpo, fila_firmas, ("B", "E"), ("H", "K"), cfg);
        hojas.push(HojaSoporte {
            nombre: "Genero",
            spec: hoja(
                "Genero",
                anterior,
                anchos_est(),
                &rangos,
                textos,
                &logos,
                cuerpo,
                "K",
                fila_firmas + 2,
                Vec::new(),
            ),
            celda_total: format!("I{r}"),
        });
        anterior = "Genero";
    }

    // ---- Edad por grado (solo si el listado trae la edad): una columna por edad
    if let Some(edad) = datos.edad.as_ref().filter(|e| !e.is_empty()) {
        let edades = &datos.edades;
        let n = edades.len() as i64;
        let col = |i: i64| letra((3 + i).max(1) as u32);
        let (ult_edad, col_total) = (col(n - 1), col(n));
        let mut anchos = vec![json!(["A", 1.27]), json!(["B", 12.5])];
        anchos.extend((0..n).map(|i| json!([col(i), 4.4])));
        anchos.push(json!([col_total, 9.0]));
        // Encabezado repartido como en el Estadístico: logo ~20 %, título ~48 %, escudo ~10 %, códigos ~20 %
        let rangos: IndexMap<&str, String> = [
            ("logo", format!("B1:{}3", col(1))),
            ("titulo", format!("{}1:{}3", col(2), col(n - 6))),
            ("escudo", format!("{}1:{}3", col(n - 5), col(n - 4))),
            ("version", format!("{}1:{col_total}1", col(n - 3))),
            ("codigo", format!("{}2:{col_total}2", col(n - 3))),
            ("pagina", format!("{}3:{col_total}3", col(n - 3))),
        ]
        .into_iter()
        .collect();
        let mut cuerpo = Vec::new();
        titulo(&mut cuerpo, fila0, ("B", &col_total), "REPORTE SYSCOLEGIOS · ESTUDIANTES POR EDAD Y GRADO", &fuente);
        cuerpo.push(celda_borde(format!("C{}:{ult_edad}{}", h - 1, h - 1), json!("EDAD (AÑOS)"), true));
        let simple = |rango: String, valor: Value, negrita: bool| {
            let mut pares = vec![("rango", json!(rango)), ("borde", json!(true))];
            if negrita {
                pares.push(("negrita", json!(true)));
            }
            pares.push(("valor", valor));
            obj(&pares)
        };
        cuerpo.push(simple(format!("B{h}"), json!("GRADO"), true));
        cuerpo.push(simple(format!("{col_total}{h}"), json!("TOTAL"), true));
        for (i, e) in edades.iter().enumerate() {
            cuerpo.push(simple(format!("{}{h}", col(i as i64)), json!(e), true));
        }
        let mut r = h;
        for (g, valores) in edad {
            r += 1;
            cuerpo.push(obj(&[
                ("rango", json!(format!("B{r}"))),
                ("borde", json!(true)),
                ("negrita", json!(true)),
                ("valor", json!(g)),
                ("alinear", json!("izquierda")),
            ]));
            for (i, v) in valores.iter().enumerate() {
                let valor = if *v == 0 { Value::Null } else { json!(v) };
                cuerpo.push(simple(format!("{}{r}", col(i as i64)), valor, false));
            }
            cuerpo.push(simple(format!("{col_total}{r}"), json!(format!("=SUM(C{r}:{ult_edad}{r})")), true));
        }
        r += 1;
        cuerpo.push(simple(format!("B{r}"), json!("TOTAL"), true));
        for i in 0..=n {
            let c = col(i);
            cuerpo.push(simple(format!("{c}{r}"), json!(format!("=SUM({c}{}:{c}{})", h + 1, r - 1)), true));
        }
        let fila_firmas = r + 5;
        let mitad = col(n / 2 + 1);
        firmas(&mut cuerpo, fila_firmas, ("B", &col(n / 2 - 2)), (&mitad, &col_total), cfg);
        hojas.push(HojaSoporte {
            nombre: "Edad",
            spec: hoja(
                "Edad",
                anterior,
                Value::Array(anchos),
                &rangos,
                textos,
                &logos,
                cuerpo,
                &col_total,
                fila_firmas + 2,
                vec![json!([h - 1, 15])],
            ),
            celda_total: format!("{col_total}{r}"),
        });
    }
    Ok(hojas)
}
