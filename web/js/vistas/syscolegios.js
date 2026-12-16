"use strict";
// ---------- Syscolegios (ADR-001): listado del mes, conciliación, sugerencias y hojas de soporte
const TITULOS_SUG = {
  ingreso: ["Ingresos detectados", "Nuevos en Syscolegios respecto al mes anterior y sin ingreso registrado."],
  retiro: ["Salidas detectadas", "Estaban en el listado del mes anterior y ya no aparecen. Se registran como retiro (puede cambiarlo a deserción o antiguo pendiente)."],
  cambio: ["Cambios de curso detectados", "El estudiante aparece en otro curso que el mes anterior."],
  repitente: ["Repitentes detectados", "En enero siguen en el mismo grado que en diciembre."],
  pendiente: ["Antiguos pendientes por formalizar", "Figuran como «No legalizado» en Syscolegios: van en la columna D del cuadro (no en matriculados)."],
};
const desgloseListado = (L) => {
  const partes = [`<b>${L.activos}</b> activos`];
  if (L.pendientes) partes.push(`<b>${L.pendientes}</b> no legalizados (antiguos pendientes)`);
  let txt = partes.join(" + ") + ` = <b>${L.total}</b> vigentes`;
  if (L.excluidos) txt += ` · no se cuentan ${Object.entries(L.estados_excluidos).map(([k, n]) => `${n} ${k}${n === 1 ? "" : "s"}`).join(", ")}`;
  return txt;
};
async function pestSyscolegios() {
  const d = E.periodo, p = d.periodo, ed = d.editable || p.origen === "importado";
  $("#contenido").innerHTML = '<p class="cargando">Conciliando con Syscolegios…</p>';
  const c = await api("GET", `/api/periodos/${E.pid}/syscolegios`);
  const L = c.listado, sop = c.soporte;
  const difs = c.por_curso.filter((x) => x.diferencia);
  const nSug = Object.values(c.sugerencias || {}).reduce((s, v) => s + v.length, 0);
  const otras = c.advertencias.filter((a) => !["V27"].includes(a.codigo));
  const totalCuadro = d.total.K;
  $("#contenido").innerHTML = `
  <div class="panel">
    <div class="panel__cabecera"><h2>Listado general de estudiantes de Syscolegios</h2>
      ${L ? `<span class="etq ${difs.length || otras.length ? "advertencia" : "cerrado"}">${difs.length || otras.length ? "con diferencias" : "todo coincide"}</span>` : ""}</div>
    ${L ? `<p class="sub">Cargado: <b>${esc(L.nombre_original || "")}</b>${L.fecha_generacion ? ` · generado en Syscolegios el <b>${esc(L.fecha_generacion)}</b>` : ""} · ${L.filas} filas.<br>
      ${desgloseListado(L)}.<br>
      ${c.anterior ? `Se compara con el listado de ${esc(c.anterior.periodo)} (${c.anterior.total} vigentes)${c.graduados ? `; ${c.graduados} graduados de 11° no se cuentan como retiros` : ""}.`
        : "No hay listado del mes anterior: solo se compara con el cuadro."}</p>`
      : `<p class="sub">Cargue el archivo que descarga de Syscolegios en la fecha de corte: el «Reporte mensual de matrículas» (trae el estado de cada estudiante) y/o el «Listado general de estudiantes» (trae edad y género); si carga los dos, se combinan. Con ellos la herramienta compara el cuadro, sugiere las novedades del mes y arma las hojas de soporte Conteo, Género y Edad.</p>`}
    ${ed ? `<div class="rejilla rejilla--form">
      <div class="campo completo"><label for="lst-archivo">${L ? "Reemplazar listado" : "Archivo del listado"} (.xlsx, .xls o .csv)</label><input id="lst-archivo" type="file" accept=".xlsx,.xlsm,.xls,.csv"></div>
      <div class="campo campo--boton"><button class="btn" id="lst-cargar">Cargar listado</button></div>
    </div>` : ""}
  </div>
  ${L ? `
  <div class="kpis">
    <div class="kpi"><b>${L.total}</b><span>Vigentes en Syscolegios (activos + no legalizados)</span></div>
    <div class="kpi"><b>${totalCuadro}</b><span>TOTAL del cuadro (K47)</span></div>
    <div class="kpi"><b class="${difs.length ? "neg" : ""}">${difs.length}</b><span>Cursos con diferencia</span></div>
    <div class="kpi"><b class="${nSug ? "neg" : ""}">${nSug}</b><span>Novedades por registrar</span></div>
  </div>
  ${p.estado === "borrador" && p.mes === 1 ? `<div class="aviso info">Enero: los matriculados iniciales pueden calcularse desde el listado para que el TOTAL de cada curso coincida con Syscolegios (C = listado − ingresos − antiguos pendientes + retiros + desertores − cambios). Registre primero las novedades del mes.
    <div class="acciones"><button class="btn sec chico" id="btn-mat-listado">Calcular matriculados desde Syscolegios</button></div></div>` : ""}
  ${p.estado === "borrador" ? Object.entries(c.sugerencias || {}).filter(([, v]) => v.length).map(([tipo, lista]) => `
    <div class="panel">
      <div class="panel__cabecera"><h2>${TITULOS_SUG[tipo][0]} <span class="cnt">${lista.length}</span></h2>
        <button class="btn chico" data-registrar="${tipo}">Registrar seleccionados</button></div>
      <p class="sub">${TITULOS_SUG[tipo][1]} Luego complete la fecha${tipo === "ingreso" || tipo === "retiro" ? " y el motivo" : ""} en Novedades.</p>
      <div class="tabla-scroll"><table class="tabla-sugerencias"><thead><tr>
        <th class="num"><input type="checkbox" data-todos="${tipo}" checked aria-label="Seleccionar todos"></th><th>Curso</th><th>Estudiante</th><th>${tipo === "cambio" ? "Cambio" : tipo === "repitente" ? "Año anterior" : tipo === "pendiente" ? "Estado" : "Edad · género"}</th></tr></thead>
      <tbody>${lista.map((e) => `<tr><td class="num"><input type="checkbox" data-sug-tipo="${tipo}" value="${esc(e.doc)}" checked aria-label="Seleccionar ${esc(e.apellidos)}"></td>
        <td><span class="chip-curso">${esc(e.curso)}</span></td>
        <td class="celda-doble"><strong>${esc(e.apellidos)} ${esc(e.nombres)}</strong><small>DI ${esc(e.doc)} · Código ${esc(e.codigo || "—")}</small></td>
        <td>${tipo === "cambio" ? `${esc(e.curso_anterior)} → ${esc(e.curso)}` : tipo === "repitente" ? esc(e.curso_anterior)
          : tipo === "pendiente" ? "No legalizado" : e.edad == null && !e.genero ? '<span class="nota">—</span>'
          : `${e.edad ?? "—"} años · ${e.genero === "F" ? "Femenino" : e.genero === "M" ? "Masculino" : "—"}`}</td></tr>`).join("")}</tbody></table></div>
    </div>`).join("") : ""}
  ${otras.length ? `<div class="panel"><h2>Diferencias con Syscolegios <span class="cnt">${otras.length}</span></h2>
    <p class="sub">Corríjalas para que el reporte coincida con Syscolegios.</p>
    <div class="tabla-scroll"><table><thead><tr><th>Regla</th><th>Campo</th><th>Valor</th><th>Qué no coincide</th><th>Qué corregir</th><th></th></tr></thead>
    <tbody>${otras.map((x, i) => `<tr><td>${x.codigo}</td><td>${esc(x.campo)}</td><td>${esc(x.valor)}</td><td>${esc(x.regla)}</td><td>${esc(x.correccion)}</td>
      <td>${x.ref?.vista && x.ref.vista !== "syscolegios" ? `<button class="btn chico sec" data-ir-sy="${i}">Ir</button>` : ""}</td></tr>`).join("")}</tbody></table></div></div>` : ""}
  <div class="panel"><h2>Comparación por curso</h2>
    <div class="tabla-scroll"><table><thead><tr><th>Curso</th><th class="num">Syscolegios</th><th class="num">TOTAL del cuadro (K)</th><th class="num">Diferencia</th></tr></thead>
    <tbody>${c.por_curso.map((x) => `<tr class="${x.diferencia ? "resaltado" : ""}"><td><span class="chip-curso">${x.curso}</span></td><td class="num">${x.syscolegios}</td>
      <td class="num">${x.cuadro ?? "—"}</td><td class="num">${x.diferencia == null ? "—" : x.diferencia === 0 ? '<span class="dif-pos">✓</span>' : `<span class="dif-neg">${x.diferencia > 0 ? "+" : ""}${x.diferencia}</span>`}</td></tr>`).join("")}</tbody>
    <tfoot><tr class="total"><td>TOTAL</td><td class="num">${L.total}</td><td class="num">${totalCuadro}</td><td class="num">${totalCuadro - L.total || "✓"}</td></tr></tfoot></table></div></div>
  ${sop ? `<div class="panel"><h2>Hojas de soporte que se generan</h2>
    <p class="sub">Se agregan al Excel después del detalle, con el encabezado del F-COL-31 y las firmas, y van en el PDF en el orden del Instructivo:
      <b>Conteo</b>${sop.genero ? ", <b>Género</b>" : ""}${sop.edad ? " y <b>Edad</b>" : ""}.
      ${!sop.genero || !sop.edad ? "Género y Edad no se generan porque el archivo cargado no trae esos datos: cargue también el «Listado general de estudiantes» del mes." : ""}</p>
    ${sop.genero ? `<div class="tabla-scroll"><table><thead><tr><th>Grado</th><th class="num">Mujeres</th><th class="num">Hombres</th><th class="num">Total</th>${sop.edad ? "<th>Edades</th>" : ""}</tr></thead>
    <tbody>${sop.genero.map(([g, m, h], i) => { const ed2 = sop.edad ? sop.edad[i][1].map((n, j) => n ? `${sop.edades[j]} años: ${n}` : "").filter(Boolean).join(" · ") : "";
      return `<tr><td>${esc(g)}</td><td class="num">${m}</td><td class="num">${h}</td><td class="num"><b>${m + h}</b></td>${sop.edad ? `<td class="nota">${ed2 || "—"}</td>` : ""}</tr>`; }).join("")}</tbody></table></div>` : ""}</div>` : ""}
  ` : ""}`;
  const bc = $("#lst-cargar");
  if (bc) bc.onclick = async () => {
    const f = $("#lst-archivo").files[0];
    if (!f) return toast("Seleccione el archivo del listado.", true);
    const b64 = await new Promise((ok) => { const r = new FileReader(); r.onload = () => ok(r.result.split(",")[1]); r.readAsDataURL(f); });
    bloquear("Leyendo el listado de Syscolegios…");
    try {
      const r = await api("POST", `/api/periodos/${E.pid}/listado`, { nombre: f.name, contenido: b64 });
      const ex = r.filas - r.total;
      toast(`Listado cargado: ${r.filas} filas → ${r.total} vigentes` + (ex ? ` (${ex} retirados u otros estados no se cuentan)` : "")
        + (r.complementados ? ` · ${r.complementados} completados con el otro archivo del mes` : "")
        + (r.errores.length ? ` · ${r.errores.length} fila(s) con problemas` : ""), r.errores.length > 0);
      if (r.errores.length) { desbloquear(); await avisar(r.errores.slice(0, 20).join("\n"), { titulo: "Filas del listado que no se pudieron leer" }); }
      await vistaPeriodo();
    } catch (e) { toast(e.message, true); } finally { desbloquear(); }
  };
  const bm = $("#btn-mat-listado");
  if (bm) bm.onclick = async () => {
    if (!(await confirmar("¿Calcular los matriculados de enero desde el listado? Se reemplazan los valores digitados.", { titulo: "Calcular matriculados", aceptar: "Calcular" }))) return;
    const r = await intentar(() => api("POST", `/api/periodos/${E.pid}/matriculas-desde-listado`, {}), "Matriculados calculados desde Syscolegios");
    if (r.negativos.length) await avisar("El cálculo daba negativo y se dejó en 0: " + r.negativos.join(", "), { titulo: "Revise estos cursos" });
    vistaPeriodo();
  };
  $$("[data-todos]").forEach((t) => (t.onchange = () => $$(`[data-sug-tipo="${t.dataset.todos}"]`).forEach((x) => (x.checked = t.checked))));
  $$("[data-registrar]").forEach((b) => (b.onclick = async () => {
    const tipo = b.dataset.registrar;
    const docs = $$(`[data-sug-tipo="${tipo}"]:checked`).map((x) => x.value);
    if (!docs.length) return toast("Seleccione al menos un estudiante.", true);
    const r = await intentar(() => api("POST", `/api/periodos/${E.pid}/sugerencias`, { tipo, docs }), `${docs.length} registro(s) creados`);
    if (r) { E.pestana = "novedades"; E.tipo = tipo; vistaPeriodo(); }
  }));
  $$("[data-ir-sy]").forEach((b) => (b.onclick = () => {
    const r = otras[+b.dataset.irSy].ref;
    E.pestana = r.vista; if (r.tipo) E.tipo = r.tipo; E.resaltar = r; vistaPeriodo();
  }));
}

