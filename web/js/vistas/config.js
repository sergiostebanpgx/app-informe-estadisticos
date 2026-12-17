"use strict";
// ------------------------------------------------------------------ CONFIGURACIÓN
function vistaConfig() {
  const c = E.estado.config;
  const opt = (id, ops) => `<select id="cf-${id}"><option value="">— seleccione —</option>${ops.map((o) => `<option ${o === c[id] ? "selected" : ""}>${o}</option>`).join("")}</select>`;
  $("#app").innerHTML = `
  <h1>Configuración</h1>
  <p class="sub">Datos fijos del colegio que se escriben en el encabezado y en las firmas del formato.</p>
  <div class="panel"><h2>Colegio</h2><div class="fila">
    <div class="campo ancho"><label>Nombre (reemplaza «COLEGIO XXXXX IED»)</label><input id="cf-colegio_nombre" value="${esc(c.colegio_nombre)}"></div>
    <div class="campo"><label>Nombre corto para el archivo</label><input id="cf-colegio_corto" value="${esc(c.colegio_corto)}"></div></div></div>
  <div class="panel"><h2>Firmas</h2><div class="fila">
    <div class="campo ancho"><label>Nombre del Rector(a)</label><input id="cf-rector_nombre" value="${esc(c.rector_nombre)}"></div>
    <div class="campo"><label>Cargo</label>${opt("rector_cargo", ["Rector", "Rectora"])}</div></div>
    <div class="fila" style="margin-top:10px">
    <div class="campo ancho"><label>Nombre de Secretaría Académica</label><input id="cf-secretaria_nombre" value="${esc(c.secretaria_nombre)}"></div>
    <div class="campo"><label>Cargo</label>${opt("secretaria_cargo", ["Secretaria Académica", "Secretario Académico"])}</div></div></div>
  <div class="panel"><h2>Oferta contractual</h2><div class="fila">
    <div class="campo"><label>Oferta</label><input id="cf-oferta" type="number" value="${esc(c.oferta)}"></div>
    <div class="campo"><label>Colchón</label><input id="cf-colchon" type="number" value="${esc(c.colchon)}"></div>
    <div class="campo"><label>Máximo</label><input id="cf-maximo" type="number" value="${esc(c.maximo)}"></div></div>
    <p class="nota">Se advierte si el TOTAL queda por debajo de la oferta o del colchón (excepto noviembre y diciembre) o si supera el máximo.</p></div>
  <button class="btn" id="cf-guardar">Guardar configuración</button>
  <p class="nota" style="margin-top:22px">La versión, el autor y las actualizaciones del programa están en <a href="#" id="cf-acerca">Acerca de</a>.</p>`;
  $("#cf-acerca").onclick = (ev) => { ev.preventDefault(); ir("acerca"); };
  $("#cf-guardar").onclick = async () => {
    const datos = {};
    for (const k of ["colegio_nombre", "colegio_corto", "rector_nombre", "rector_cargo", "secretaria_nombre", "secretaria_cargo", "oferta", "colchon", "maximo"]) datos[k] = $("#cf-" + k).value;
    datos.colegio_nombre = datos.colegio_nombre.toUpperCase();
    await intentar(() => api("POST", "/api/config", datos), "Configuración guardada");
    ir("config");
  };
}
