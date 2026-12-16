"use strict";
// ------------------------------------------------------------------ PERÍODO
async function vistaPeriodo() {
  const d = await api("GET", `/api/periodos/${E.pid}`);
  E.periodo = d;
  E.validacion = d.periodo.origen === "importado" ? [] : await api("GET", `/api/periodos/${E.pid}/validar`);
  const p = d.periodo;
  const nErr = E.validacion.filter((v) => v.severidad === "error").length;
  const nAdv = E.validacion.length - nErr;
  const nNov = d.novedades.length;
  const imp = p.origen === "importado";
  $("#app").innerHTML = `
  <p><a href="#" id="volver">← Períodos</a></p>
  <h1>${esc(p.etiqueta)} <span class="etq ${p.estado}">${p.estado}</span> ${imp ? "" : `<span class="etq">V${p.version}</span>`}</h1>
  <div class="kpis">
    <div class="kpi"><b>${d.total.K}</b><span>TOTAL matriculados (K47)</span></div>
    ${imp ? "" : `<div class="kpi"><b>${nNov}</b><span>Novedades registradas</span></div>
    <div class="kpi"><b class="${nErr ? "neg" : ""}">${nErr}</b><span>Errores</span></div>
    <div class="kpi"><b>${nAdv}</b><span>Advertencias</span></div>
    <div class="kpi"><span>Fecha de corte</span><input id="fecha-corte" type="date" value="${p.fecha_corte}" ${d.editable ? "" : "disabled"}></div>`}
  </div>
  ${imp ? '<div class="aviso info">Cuadro importado de un archivo ya reportado: es de solo lectura y sirve de referencia para el mes siguiente.</div>' : ""}
  ${p.estado === "enviado" ? `<div class="aviso adv">La V${p.version} está enviada a revisión y congelada. Si piden ajustes, regístrelos en «Generar y enviar» para abrir la V${p.version + 1}.</div>` : ""}
  ${p.estado === "cerrado" ? '<div class="aviso ok">Período cerrado: la versión aprobada y su PDF quedaron guardados y congelados.</div>' : ""}
  <div class="pestanas">
    ${pest("cuadro", "Cuadro estadístico")}
    ${pest("syscolegios", "Syscolegios", imp ? undefined : E.validacion.filter((v) => /^V(2[7-9]|3[0-2])$/.test(v.codigo)).length)}
    ${imp ? "" : pest("novedades", "Novedades", nNov) + pest("validacion", "Validación", nErr + nAdv) + pest("generar", "Generar y enviar")}
  </div>
  <div id="contenido"></div>`;
  $("#volver").onclick = (e) => { e.preventDefault(); ir("periodos"); };
  $$(".pestana").forEach((b) => (b.onclick = () => { E.pestana = b.dataset.p; vistaPeriodo(); }));
  const fc = $("#fecha-corte");
  if (fc) fc.onchange = () => intentar(() => api("POST", `/api/periodos/${E.pid}/fecha`, { fecha: fc.value }), "Fecha de corte actualizada").then(vistaPeriodo);
  if (imp && !["cuadro", "syscolegios"].includes(E.pestana)) E.pestana = "cuadro";
  ({ cuadro: pestCuadro, syscolegios: pestSyscolegios, novedades: pestNovedades, validacion: pestValidacion, generar: pestGenerar }[E.pestana] || pestCuadro)();
}
const pest = (id, txt, n) => `<button class="pestana ${E.pestana === id ? "activa" : ""}" data-p="${id}">${txt}${n !== undefined ? `<span class="cnt">${n}</span>` : ""}</button>`;

