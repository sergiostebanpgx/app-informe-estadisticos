"use strict";
// ------------------------------------------------------------------ PERÍODOS
function vistaPeriodos() {
  const ps = E.estado.periodos, hoy = new Date();
  const sig = siguientePeriodo(ps, hoy);
  $("#app").innerHTML = `
  <h1>Períodos de reporte</h1>
  <p class="sub">Cada mes es un período. Un período cerrado no se modifica; las correcciones crean una nueva versión (V1, V2…).</p>
  <div class="panel">
    <h2>Nuevo período</h2>
    <div class="rejilla rejilla--form">
      <div class="campo"><label for="np-mes">Mes</label><select id="np-mes">${MESES().map((m, i) => `<option value="${i + 1}" ${i + 1 === sig.mes ? "selected" : ""}>${m}</option>`).join("")}</select></div>
      <div class="campo"><label for="np-anio">Año</label>${selAnio("np-anio", sig.anio)}</div>
      <div class="campo campo--boton"><button class="btn" id="np-crear">Crear período</button></div>
    </div>
    <p class="nota">Febrero a diciembre toman los matriculados del TOTAL del mes anterior, que debe estar cerrado. En enero se digitan los matriculados iniciales del año.</p>
  </div>
  <div class="panel">
    <h2>Períodos registrados</h2>
    ${ps.length ? `<div class="tabla-scroll"><table>
      <thead><tr><th>Período</th><th>Estado</th><th class="num">Versión</th><th class="num">Total (K47)</th><th class="num">Novedades</th><th>Último archivo</th><th></th></tr></thead>
      <tbody>${ps.map((p) => `<tr>
        <td><b>${esc(p.etiqueta)}</b></td>
        <td><span class="etq ${p.estado}">${p.estado}</span></td>
        <td class="num">${p.origen === "importado" ? "—" : "V" + p.version}</td>
        <td class="num">${p.total}</td>
        <td class="num">${p.origen === "importado" ? "—" : p.novedades}</td>
        <td class="nowrap">${p.ultima_generacion ? `<a class="enlace-archivo" href="/descargar?archivo=${encodeURIComponent(p.ultima_generacion.archivo)}" title="${esc(p.ultima_generacion.archivo.split(/[\\/]/).pop())}">Excel V${p.ultima_generacion.version}</a>` : '<span class="nota">—</span>'}</td>
        <td class="acc"><button class="btn chico" data-abrir="${p.id}">Abrir</button>
          ${p.estado === "borrador" && p.version === 0 ? `<button class="btn chico peligro" data-eliminar="${p.id}">Eliminar</button>` : ""}</td>
      </tr>`).join("")}</tbody></table></div>` : '<p class="nota">Aún no hay períodos. Importe el último cuadro reportado (diciembre) y luego cree enero.</p>'}
  </div>
  <div class="panel">
    <h2>Importar un cuadro ya reportado</h2>
    <p class="sub">Carga el cuadro «Estadístico» de un archivo F-COL-31 V3 ya enviado (por ejemplo, diciembre 2025) como punto de partida del histórico. Queda de solo lectura.</p>
    <div class="rejilla rejilla--form">
      <div class="campo completo"><label for="imp-archivo">Archivo del reporte (.xlsx)</label><input id="imp-archivo" type="file" accept=".xlsx"></div>
      <div class="campo"><label for="imp-mes">Mes del reporte</label><select id="imp-mes">${MESES().map((m, i) => `<option value="${i + 1}" ${i === 11 ? "selected" : ""}>${m}</option>`).join("")}</select></div>
      <div class="campo"><label for="imp-anio">Año del reporte</label>${selAnio("imp-anio", hoy.getFullYear() - 1)}</div>
      <div class="campo campo--boton"><button class="btn sec" id="imp-btn">Importar cuadro</button></div>
    </div>
  </div>`;
  $("#np-crear").onclick = () => intentar(async () => {
    const p = await api("POST", "/api/periodos", { anio: +$("#np-anio").value, mes: +$("#np-mes").value });
    E.pestana = "cuadro"; ir("periodo", p.id);
  });
  $$("[data-abrir]").forEach((b) => (b.onclick = () => { E.pestana = "cuadro"; ir("periodo", +b.dataset.abrir); }));
  $$("[data-eliminar]").forEach((b) => (b.onclick = async () => {
    if (!confirm("¿Eliminar este período en borrador y todas sus novedades? No se puede deshacer.")) return;
    await intentar(() => api("DELETE", `/api/periodos/${b.dataset.eliminar}`), "Período eliminado"); ir("periodos");
  }));
  $("#imp-btn").onclick = importar;
}
function selAnio(id, valor) {
  const actual = new Date().getFullYear();
  const anios = [];
  for (let a = actual + 1; a >= 2020; a--) anios.push(a);
  return `<select id="${id}">${anios.map((a) => `<option value="${a}" ${a === valor ? "selected" : ""}>${a}</option>`).join("")}</select>`;
}
function siguientePeriodo(ps, hoy) {
  const app = ps.filter((p) => p.origen !== "importado" || true);
  if (!app.length) return { anio: hoy.getFullYear(), mes: hoy.getMonth() + 1 };
  const u = app[0];
  return u.mes === 12 ? { anio: u.anio + 1, mes: 1 } : { anio: u.anio, mes: u.mes + 1 };
}
async function importar() {
  const f = $("#imp-archivo").files[0];
  if (!f) return toast("Seleccione el archivo.", true);
  const b64 = await new Promise((ok) => { const r = new FileReader(); r.onload = () => ok(r.result.split(",")[1]); r.readAsDataURL(f); });
  bloquear("Leyendo el cuadro…");
  try {
    const r = await api("POST", "/api/importar", { contenido: b64, anio: +$("#imp-anio").value, mes: +$("#imp-mes").value });
    toast(`Importado. Total del cuadro: ${r.total.K}` + (r.avisos.length ? ` (${r.avisos.length} aviso(s))` : ""));
    if (r.avisos.length) alert("Avisos de la importación:\n" + r.avisos.join("\n"));
    ir("periodos");
  } catch (e) { toast(e.message, true); } finally { desbloquear(); }
}

