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
        <td>${etqEstado(p)}</td>
        <td class="num">${p.origen === "importado" ? "—" : "V" + p.version}</td>
        <td class="num">${p.total}</td>
        <td class="num">${p.origen === "importado" ? "—" : p.novedades}</td>
        <td class="nowrap">${p.ultima_generacion ? `<a class="enlace-archivo" href="/descargar?archivo=${encodeURIComponent(p.ultima_generacion.archivo)}" title="${esc(p.ultima_generacion.archivo.split(/[\\/]/).pop())}">Excel V${p.ultima_generacion.version}</a>` : '<span class="nota">—</span>'}</td>
        <td class="acc"><button class="btn chico" data-abrir="${p.id}">Abrir</button>${accionesPeriodo(p)}</td>
      </tr>`).join("")}</tbody></table></div>` : '<p class="nota">Aún no hay períodos. Importe el último cuadro reportado (diciembre) y luego cree enero.</p>'}
  </div>
  <div class="panel">
    <h2>Importar un reporte ya enviado</h2>
    <p class="sub">Carga un archivo F-COL-31 V3 que se envió sin la herramienta. <b>Aprobado:</b> solo el cuadro, de solo lectura, como punto de partida del histórico (por ejemplo, diciembre 2025); revíselo y apruébelo para que quede congelado. <b>Enviado, en revisión:</b> el cuadro y su detalle de novedades quedan como la versión enviada, para aprobarla y cerrarla o registrar ajustes; se muestra si el detalle cuadra con el cuadro.</p>
    <div class="rejilla rejilla--form">
      <div class="campo completo"><label for="imp-archivo">Archivo del reporte (.xlsx)</label><input id="imp-archivo" type="file" accept=".xlsx"></div>
      <div class="campo"><label for="imp-modo">El reporte está</label><select id="imp-modo"><option value="aprobado">Aprobado</option><option value="enviado">Enviado, en revisión</option></select></div>
      <div class="campo"><label for="imp-version">Versión enviada</label><select id="imp-version">${[0, 1, 2, 3, 4, 5].map((v) => `<option value="${v}" ${v === 1 ? "selected" : ""}>V${v}</option>`).join("")}</select></div>
      <div class="campo"><label for="imp-mes">Mes del reporte</label><select id="imp-mes">${MESES().map((m, i) => `<option value="${i + 1}" ${i === 11 ? "selected" : ""}>${m}</option>`).join("")}</select></div>
      <div class="campo"><label for="imp-anio">Año del reporte</label>${selAnio("imp-anio", hoy.getFullYear() - 1)}</div>
      <div class="campo completo"><label for="imp-listado">Listado de Syscolegios del mes (opcional, .xlsx o .csv)</label><input id="imp-listado" type="file" accept=".xlsx,.xls,.csv"></div>
      <div class="campo campo--boton"><button class="btn sec" id="imp-btn">Importar reporte</button></div>
    </div>
  </div>`;
  $("#np-crear").onclick = () => intentar(async () => {
    const p = await api("POST", "/api/periodos", { anio: +$("#np-anio").value, mes: +$("#np-mes").value });
    E.pestana = "cuadro"; ir("periodo", p.id);
  });
  $$("[data-abrir]").forEach((b) => (b.onclick = () => { E.pestana = "cuadro"; ir("periodo", +b.dataset.abrir); }));
  $$("[data-validar]").forEach((b) => (b.onclick = () => { E.pestana = "validacion"; ir("periodo", +b.dataset.validar); }));
  $$("[data-aprobar]").forEach((b) => (b.onclick = () => aprobarPeriodo(ps.find((p) => p.id === +b.dataset.aprobar)).then((ok) => ok && ir("periodos"))));
  $$("[data-eliminar]").forEach((b) => (b.onclick = async () => {
    const p = ps.find((x) => x.id === +b.dataset.eliminar);
    if (!(await confirmar(`¿Eliminar ${p.etiqueta} y todo lo que tiene (novedades, listado y versiones)? No se puede deshacer.`, { titulo: "Eliminar período", aceptar: "Eliminar", peligro: true }))) return;
    await intentar(() => api("DELETE", `/api/periodos/${p.id}`), "Período eliminado"); ir("periodos");
  }));
  $("#imp-btn").onclick = importar;
  // La versión enviada se toma del nombre del archivo («…_V1.xlsx») cuando se puede
  $("#imp-archivo").addEventListener("change", () => {
    const f = $("#imp-archivo").files[0], m = f && /_V(\d+)/i.exec(f.name);
    if (m && $("#imp-version").querySelector(`option[value="${+m[1]}"]`)) { $("#imp-version").value = String(+m[1]); $("#imp-version").dispatchEvent(new Event("change")); }
  });
}
/** Etiqueta del estado: un cuadro importado sin aprobar se marca «por aprobar». */
function etqEstado(p) {
  const texto = p.estado === "importado" ? "importado · por aprobar" : p.estado === "enviado" ? "enviado · en revisión" : p.estado;
  return `<span class="etq ${p.estado}">${texto}</span>`;
}
/** Acciones según el estado: validar lo que se puede revisar, aprobar lo enviado o importado, eliminar lo no aprobado. */
function accionesPeriodo(p) {
  const b = [];
  if (p.origen !== "importado" && p.estado !== "cerrado") b.push(`<button class="btn chico sec" data-validar="${p.id}">Validar</button>`);
  if (p.estado === "enviado" || p.estado === "importado") b.push(`<button class="btn chico sec" data-aprobar="${p.id}">Aprobar</button>`);
  if ((p.estado === "borrador" && p.version === 0) || p.estado === "importado" || (p.origen === "archivo" && p.estado === "enviado" && p.versiones_cerradas.length === 1))
    b.push(`<button class="btn chico peligro" data-eliminar="${p.id}">Eliminar</button>`);
  return b.join("");
}
/**
 * Aprueba un período: el cuadro importado queda cerrado y congelado; la versión enviada se aprueba,
 * se genera su PDF definitivo y el mes se cierra. En ambos casos sus totales son la base del mes siguiente.
 */
async function aprobarPeriodo(p) {
  const imp = p.origen === "importado";
  const texto = imp
    ? `¿El cuadro importado de ${p.etiqueta} es el cierre aprobado? Quedará congelado (no se podrá eliminar ni cambiar) y su TOTAL (${p.total}) serán los matriculados del mes siguiente.`
    : `¿La V${p.version} de ${p.etiqueta} fue aprobada? Se generará el PDF definitivo y el mes quedará cerrado y congelado; su TOTAL (${p.total}) serán los matriculados del mes siguiente.`;
  if (!(await confirmar(texto, { titulo: imp ? "Aprobar cuadro importado" : "Aprobar y cerrar", aceptar: "Aprobar" }))) return false;
  if (!imp) bloquear("Generando el PDF definitivo…");
  try {
    await api("POST", `/api/periodos/${p.id}/aprobar`, {});
    toast(imp ? `${p.etiqueta} aprobado y congelado` : "Período cerrado y PDF generado");
    return true;
  } catch (e) { toast(e.message, true); return false; } finally { desbloquear(); }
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
const leerArchivo = (f) => new Promise((ok) => { const r = new FileReader(); r.onload = () => ok(r.result.split(",")[1]); r.readAsDataURL(f); });
async function importar() {
  const f = $("#imp-archivo").files[0];
  if (!f) return toast("Seleccione el archivo.", true);
  const modo = $("#imp-modo").value, l = $("#imp-listado").files[0];
  const cuerpo = { contenido: await leerArchivo(f), nombre: f.name, anio: +$("#imp-anio").value, mes: +$("#imp-mes").value, modo };
  if (modo === "enviado") cuerpo.version = +$("#imp-version").value;
  if (l) cuerpo.listado = { nombre: l.name, contenido: await leerArchivo(l) };
  bloquear(modo === "enviado" ? "Leyendo el cuadro y el detalle…" : "Leyendo el cuadro…");
  try {
    const r = await api("POST", "/api/importar", cuerpo);
    if (modo === "enviado") {
      toast(`Importado como V${r.version} enviada: ${r.novedades} novedad(es). TOTAL ${r.total.K}`);
      desbloquear();
      await avisar(r.avisos.join("\n") + "\n\nRevise la validación. Si la aprueban, use «Aprobar»; si piden ajustes, regístrelos en «Generar y enviar».", { titulo: "Informe de la importación" });
      E.pestana = "validacion"; ir("periodo", r.periodo_id);
    } else {
      toast(`Importado. Total del cuadro: ${r.total.K}` + (r.avisos.length ? ` (${r.avisos.length} aviso(s))` : ""));
      desbloquear();
      await avisar((r.avisos.length ? r.avisos.join("\n") + "\n\n" : "")
        + `Revise el cuadro y, si es el cierre aprobado, use «Aprobar»: quedará congelado y su TOTAL (${r.total.K}) serán los matriculados del mes siguiente.`,
        { titulo: "Cuadro importado" });
      E.pestana = "cuadro"; ir("periodo", r.periodo_id);
    }
  } catch (e) { toast(e.message, true); } finally { desbloquear(); }
}

