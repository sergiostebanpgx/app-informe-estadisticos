"use strict";
// ------------------------------------------------------------------ ACERCA DE
// Versión, autor y actualizaciones del programa (ADR-005).
const REPO_VERSIONES = "https://github.com/sergiostebanpgx/app-informe-estadisticos/releases";

function vistaAcerca() {
  const v = E.estado.version ? esc(E.estado.version) : "—";
  $("#app").innerHTML = `
  <h1>Acerca de</h1>
  <p class="sub">Versión instalada, autor y actualizaciones del programa.</p>
  <div class="panel"><h2>Informe Estadístico</h2>
    <div class="kpis">
      <div class="kpi"><b>${v}</b><span>Versión instalada</span></div>
      <div class="kpi"><b>V.3</b><span>Formato oficial F-COL-31 (30/06/2025)</span></div>
    </div>
    <p class="nota">Estadístico de matrículas del Colegio ${esc(titulo(E.estado.config.colegio_nombre))} IED: registra las novedades de cada mes, concilia con el listado de Syscolegios, valida las reglas del formato oficial y genera el Excel y su PDF. Los datos se guardan solo en este equipo.</p></div>
  <div class="panel"><h2>Desarrollador</h2>
    <p class="sub" style="margin-bottom:14px"><b>Sergio Steban Parra Guarnizo</b></p>
    <div class="acciones-act" style="margin-top:0">
      <a class="btn sec" href="https://sergiostebanpgx.nemeziz.dev" target="_blank" rel="noopener">Portafolio</a>
      <a class="btn sec" href="https://nemeziz.dev" target="_blank" rel="noopener">nemeziz.dev</a>
      <a class="btn sec" href="${REPO_VERSIONES}" target="_blank" rel="noopener">Historial de versiones</a>
    </div></div>
  <div class="panel" id="panel-act"><h2>Actualizaciones</h2><p class="nota">Consultando…</p></div>`;
  pintarActualizaciones();
}

// ------------------------------------------------------------------ ACTUALIZACIONES
/** Notas de la versión (Markdown sencillo del CHANGELOG) como lista. */
function notasHtml(texto) {
  let html = "", abierta = false;
  const cerrar = () => { if (abierta) { html += "</ul>"; abierta = false; } };
  for (const linea of String(texto || "").split(/\r?\n/)) {
    const t = linea.trim();
    if (!t) continue;
    if (t.startsWith("#")) { cerrar(); html += `<p class="nota"><b>${esc(t.replace(/^#+\s*/, ""))}</b></p>`; continue; }
    if (!abierta) { html += '<ul class="lista-ok">'; abierta = true; }
    html += `<li>${esc(t.replace(/^[-*]\s+/, "").replace(/\*\*/g, ""))}</li>`;
  }
  cerrar();
  return html;
}
/** «Hoy 08:24», «Ayer 08:24» o «17-12-2026» (cabe en la tarjeta). */
function fechaHora(s) {
  if (!s) return "—";
  const dia = String(s).slice(0, 10), hora = String(s).slice(11, 16);
  const iso = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  const hoy = new Date(), ayer = new Date(Date.now() - 86400000);
  if (dia === iso(hoy)) return `Hoy ${hora}`;
  if (dia === iso(ayer)) return `Ayer ${hora}`;
  return fechaTxt(dia);
}
const megas = (b) => (b / 1048576).toLocaleString("es-CO", { maximumFractionDigits: 1 }) + " MB";

async function pintarActualizaciones() {
  clearTimeout(pintarActualizaciones._t);
  const caja = $("#panel-act");
  if (!caja) return;
  let a;
  try { a = await api("GET", "/api/actualizaciones"); }
  catch (e) { caja.innerHTML = `<h2>Actualizaciones</h2><div class="aviso error">${esc(e.message)}</div>`; return; }
  if (!document.body.contains(caja)) return;   // ya se cambió de vista
  const d = a.disponible;
  const pct = a.total ? Math.min(100, Math.floor((a.descargado * 100) / a.total)) : 0;
  const estados = {
    inactivo: ["info", "Aún no se ha comprobado en esta sesión."],
    buscando: ["info", "Buscando versiones nuevas…"],
    al_dia: ["ok", "Está al día: tiene la última versión publicada."],
    descargando: ["info", `Descargando la versión ${esc(d?.version)} en segundo plano… ${pct} % (${megas(a.descargado)} de ${megas(a.total)}). Puede seguir trabajando.`],
    lista: ["ok", `La versión ${esc(d?.version)} está descargada y verificada. Instálela cuando quiera: el programa se cerrará y volverá a abrirse en unos segundos.`],
    manual: ["adv", esc(a.mensaje)],
    instalando: ["info", esc(a.mensaje || "Instalando…")],
    error: ["error", esc(a.mensaje || "No se pudo comprobar.")],
  };
  const [clase, texto] = a.habilitado ? estados[a.fase] : ["adv", esc(a.motivo)];
  const ocupado = ["buscando", "descargando", "instalando"].includes(a.fase);
  caja.innerHTML = `<h2>Actualizaciones</h2>
    <div class="kpis">
      <div class="kpi"><b>${esc(a.instalada)}</b><span>Versión instalada</span></div>
      <div class="kpi"><b>${d ? esc(d.version) : "—"}</b><span>${d ? "Versión nueva disponible" : "Versión más reciente disponible"}</span></div>
      <div class="kpi"><b>${a.ultima_comprobacion ? esc(fechaHora(a.ultima_comprobacion)) : "—"}</b><span>Última comprobación</span></div>
    </div>
    <div class="aviso ${clase}" role="status">${texto}</div>
    ${a.fase === "descargando" ? `<div class="progreso" role="progressbar" aria-label="Descarga de la actualización" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${pct}"><span style="width:${pct}%"></span></div>` : ""}
    ${d && d.notas ? `<p class="nota">Novedades de la versión ${esc(d.version)}${d.fecha ? ` · publicada el ${fechaTxt(d.fecha)}` : ""}${d.sistema ? ` · ${esc(d.sistema)}` : ""}</p>${notasHtml(d.notas)}` : ""}
    <div class="acciones-act">
      ${a.habilitado ? `<button class="btn ${a.fase === "lista" ? "sec" : ""}" id="act-buscar" ${ocupado ? "disabled" : ""}>Buscar actualizaciones</button>` : ""}
      ${a.fase === "lista" ? `<button class="btn" id="act-instalar">Actualizar y reiniciar</button>` : ""}
      ${!a.habilitado || a.fase === "manual" ? `<a class="btn sec" href="${esc(a.pagina_versiones)}/latest" target="_blank" rel="noopener">Descargar el instalador</a>` : ""}
    </div>
    <p class="nota">Las versiones se descargan de las publicaciones oficiales en GitHub y, antes de instalarse, se comprueban su firma digital y su suma SHA-256. Sus datos (Documentos\\Informe Estadistico) no se modifican.</p>`;
  const buscar = $("#act-buscar");
  if (buscar) buscar.onclick = async () => { await intentar(() => api("POST", "/api/actualizaciones/buscar", {})); pintarActualizaciones(); };
  const instalar = $("#act-instalar");
  if (instalar) instalar.onclick = () => instalarActualizacion(d.version);
  avisoLateral(a.fase === "lista" ? d.version : null);
  if (ocupado) pintarActualizaciones._t = setTimeout(pintarActualizaciones, 600);
}

async function instalarActualizacion(version) {
  const ok = await confirmar(`Se cerrará Informe Estadístico, se instalará la versión ${version} y el programa se volverá a abrir solo. Guarde antes lo que esté escribiendo. Sus datos no cambian.`,
    { titulo: "Actualizar y reiniciar", aceptar: "Actualizar y reiniciar" });
  if (!ok) return;
  try {
    await api("POST", "/api/actualizaciones/instalar", {});
    bloquear(`Instalando la versión ${version}… El programa se cerrará y volverá a abrirse en unos segundos.`);
  } catch (e) { toast(e.message, true); }
}

