"use strict";
// ---------- Novedades
const CAMPOS = {
  ingreso: [["obs_lista", "Observación (lista oficial)", "lista:motivos_ingreso"], ["obs_detalle", "Detalle (2.ª columna de observación; en unificación de hermanos, nombre del hermano)"],
            ["alianza_colegio", "Si viene de un colegio de Alianza: ¿cuál?"], ["nacionalidad", "Nacionalidad (solo si es extranjero)"]],
  retiro: [["obs_lista", "Motivo de retiro (lista oficial, igual a F-COL-79)", "lista:motivos_retiro"], ["obs_detalle", "Detalle: colegio, ciudad, localidad o país"],
           ["alianza_colegio", "Si se traslada a un colegio de Alianza: ¿cuál?"]],
  desercion: [["obs_lista", "Motivo de la deserción"], ["obs_detalle", "Detalle (adjuntar acta de deserción firmada)"]],
  cambio: [["curso_destino", "Curso de destino (ingresa a)", "cursos"], ["obs_detalle", "Detalle (ej.: Promoción anticipada aprobada por Consejo …)"]],
  repitente: [["obs_lista", "Observación", "sug:Estudiante nuevo|Estudiante antiguo"], ["obs_detalle", "Detalle"]],
  pendiente: [["obs_lista", "Observación"], ["obs_detalle", "Detalle"]],
  reprobado: [["obs_lista", "Observación", "sug:Doble repitencia|Extraedad|Repitente por primera vez"], ["obs_detalle", "Detalle"]],
  extranjero: [["nacionalidad", "Nacionalidad"], ["obs_detalle", "Detalle"]],
};
const AYUDA = {
  ingreso: "Estudiantes nuevos matriculados durante el mes (columna F). En enero incluya Jardín, Transición y Primero matriculados al final del año anterior. Tutela o derecho de petición: adjunte el soporte.",
  retiro: "Estudiantes retirados durante el mes (columna G). Si el motivo es «Otro», debe coincidir con SIMPADE.",
  desercion: "Deserción identificada durante el mes después del debido proceso (columna H). Adjunte el acta de deserción firmada.",
  cambio: "Cambio de curso o grado (columna J): resta 1 en el curso de origen y suma 1 en el de destino. En «Curso» va el de origen.",
  repitente: "Repitentes (columna E, no suma al TOTAL). Se reporta en enero o cuando ingresa un repitente nuevo; si es nuevo, regístrelo también en Ingresos.",
  pendiente: "Antiguos pendientes por formalizar matrícula (columna D). Solo en diciembre y enero.",
  reprobado: "Reprobados del año (columna I, no suma al TOTAL). Se reportan en noviembre; en diciembre aparecen en el consolidado.",
  extranjero: "Registro de estudiantes extranjeros del año (no cambia el cuadro). En diciembre se arma el consolidado con su estado Activo/Retirado. Los ingresos con nacionalidad se incluyen automáticamente.",
};
function pestNovedades() {
  const d = E.periodo, ed = d.editable, t = E.tipo;
  const cuenta = (k) => d.novedades.filter((n) => n.tipo === k).length;
  const lista = d.novedades.filter((n) => n.tipo === t).sort((a, b) =>
    (E.estado.cursos.indexOf(a.curso) - E.estado.cursos.indexOf(b.curso)) || String(a.nombres).localeCompare(b.nombres, "es"));
  const n = E.editando ? d.novedades.find((x) => x.id === E.editando) : null;
  const extra = CAMPOS[t];
  const avisoMes = (t === "reprobado" && d.periodo.mes !== 11) ? '<div class="aviso adv">Los reprobados se reportan en noviembre.</div>'
                 : (t === "pendiente" && ![12, 1].includes(d.periodo.mes)) ? '<div class="aviso adv">Los antiguos pendientes se reportan en diciembre y enero.</div>' : "";
  $("#contenido").innerHTML = `
  <div class="subpestanas">${Object.entries(E.estado.tipos).map(([k, v]) => `<button class="subpestana ${k === t ? "activa" : ""}" data-t="${k}">${v} (${cuenta(k)})</button>`).join("")}</div>
  <p class="sub">${AYUDA[t]}</p>${avisoMes}
  ${ed ? `<div class="panel">
    <h2>${n ? "Editar registro" : "Agregar registro"}</h2>
    <div class="rejilla rejilla--4">
      <div class="campo"><label for="f-di">No. DI</label><input id="f-di" inputmode="numeric" autocomplete="off" value="${esc(n?.di ?? "")}" placeholder="Documento del estudiante">
        <small class="campo__ayuda">Si ya tuvo una novedad, se llenan sus datos.</small></div>
      <div class="campo"><label for="f-fecha">Fecha de la novedad</label><input id="f-fecha" type="date" data-mes-inicial="${d.periodo.anio}-${String(d.periodo.mes).padStart(2, "0")}" value="${n?.fecha ?? ""}"></div>
      <div class="campo"><label for="f-codigo">Código</label><input id="f-codigo" autocomplete="off" value="${esc(n?.codigo ?? "")}" placeholder="Código Syscolegios"></div>
      <div class="campo"><label for="f-curso">${t === "cambio" ? "Curso de origen" : "Curso"}</label>${selCursos("f-curso", n?.curso)}</div>
      <div class="campo completo"><label for="f-nombres">Apellidos y nombres</label><input id="f-nombres" autocomplete="off" value="${esc(n?.nombres ?? "")}" placeholder="Primero apellidos, luego nombres"></div>
      ${extra.map(([k, lbl, tipo]) => `<div class="campo mitad"><label for="f-${k}">${lbl}</label>${control(k, tipo, n?.[k])}</div>`).join("")}
    </div>
    <div class="acciones acciones--form">${n ? '<button class="btn sec" id="f-cancelar">Cancelar</button>' : ""}
      <button class="btn" id="f-guardar">${n ? "Guardar cambios" : "Agregar registro"}</button></div>
  </div>` : ""}
  <div class="panel">
    <div class="panel__cabecera">
      <h2>${E.estado.tipos[t]} registrados <span class="cnt">${lista.length}</span></h2>
      ${lista.length > 5 ? `<div class="buscador"><svg class="icono" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>
        <input id="buscar-nov" type="search" placeholder="Buscar por nombre, documento o curso" autocomplete="off"></div>` : ""}
    </div>
    ${lista.length ? `<div class="tabla-scroll"><table class="tabla-registros">
      <thead><tr><th class="num">#</th><th>Fecha</th><th>Curso</th><th>Estudiante</th><th>${t === "cambio" ? "Cambio" : t === "extranjero" ? "Nacionalidad" : "Observación"}</th>${ed ? '<th class="acc"></th>' : ""}</tr></thead>
      <tbody>${lista.map((x, i) => {
        const obs = t === "cambio" ? `Sale de ${x.curso} e ingresa a ${x.curso_destino || "—"}` : t === "extranjero" ? (x.nacionalidad || "") : (x.obs_lista || "");
        const marcas = [x.alianza_colegio ? `<span class="etq azul">Alianza: ${esc(x.alianza_colegio)}</span>` : "",
                        x.nacionalidad && t !== "extranjero" ? `<span class="etq">Extranjero: ${esc(x.nacionalidad)}</span>` : ""].join("");
        const buscar = [x.nombres, x.di, x.codigo, x.curso, x.curso_destino].join(" ").toLowerCase();
        return `<tr data-id="${x.id}" data-buscar="${esc(buscar)}">
          <td class="num nota">${i + 1}</td>
          <td class="nowrap">${fechaTxt(x.fecha)}</td>
          <td><span class="chip-curso">${esc(x.curso || "—")}</span></td>
          <td class="celda-doble"><strong>${esc(x.nombres || "(sin nombre)")}</strong><small>DI ${esc(x.di || "—")} · Código ${esc(x.codigo || "—")}</small></td>
          <td class="celda-doble">${obs ? esc(obs) : '<span class="nota">—</span>'}${x.obs_detalle ? `<small>${esc(x.obs_detalle)}</small>` : ""}${marcas ? `<div class="marcas">${marcas}</div>` : ""}</td>
          ${ed ? `<td class="acc">
            <button class="boton-icono" data-ed="${x.id}" title="Editar" aria-label="Editar ${esc(x.nombres)}"><svg class="icono" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg></button>
            <button class="boton-icono boton-icono--peligro" data-del="${x.id}" title="Quitar" aria-label="Quitar ${esc(x.nombres)}"><svg class="icono" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/></svg></button>
          </td>` : ""}</tr>`;
      }).join("")}</tbody></table></div>
      <p class="nota oculto" id="sin-resultados">Ningún registro coincide con la búsqueda.</p>`
      : '<p class="nota">Sin registros. Si no hubo novedades de este tipo, la tabla no aparece en el reporte.</p>'}
  </div>
  ${ed ? `<div class="panel"><details><summary>Pegar varias filas desde Excel</summary>
    <p class="nota">Copie las filas en Excel y péguelas aquí. Columnas en este orden: Fecha (DD-MM-AAAA) · Código · ${t === "cambio" ? "Curso origen" : "Curso"} · Apellidos y nombres · No. DI · ${t === "cambio" ? "Curso destino" : t === "extranjero" ? "Nacionalidad" : "Observación"} · Detalle</p>
    <textarea id="pegar-txt" placeholder="31-01-2026&#9;12345&#9;101&#9;PEREZ GOMEZ ANA&#9;1023456789&#9;Asignación SED&#9;"></textarea>
    <div class="acciones"><button class="btn sec" id="pegar-btn">Cargar filas</button></div></details></div>` : ""}`;
  $$(".subpestana").forEach((b) => (b.onclick = () => { E.tipo = b.dataset.t; E.editando = null; pestNovedades(); }));
  const buscar = $("#buscar-nov");
  if (buscar) buscar.oninput = () => {
    const q = buscar.value.trim().toLowerCase();
    let visibles = 0;
    $$(".tabla-registros tbody tr").forEach((tr) => { const ok = !q || tr.dataset.buscar.includes(q); tr.hidden = !ok; visibles += ok; });
    $("#sin-resultados").classList.toggle("oculto", visibles > 0);
  };
  if (!ed) return;
  $("#f-guardar").onclick = guardarNovedad;
  const c = $("#f-cancelar"); if (c) c.onclick = () => { E.editando = null; pestNovedades(); };
  $("#f-di").onchange = autocompletar;
  $$("[data-sug]").forEach((b) => (b.onclick = () => { const i = $("#" + b.dataset.para); i.value = b.dataset.sug; i.focus(); }));
  $$("[data-ed]").forEach((b) => (b.onclick = () => { E.editando = +b.dataset.ed; pestNovedades(); window.scrollTo(0, 0); }));
  $$("[data-del]").forEach((b) => (b.onclick = async () => {
    if (!(await confirmar("¿Quitar este registro?", { titulo: "Quitar registro", aceptar: "Quitar", peligro: true }))) return;
    await intentar(() => api("DELETE", `/api/periodos/${E.pid}/novedades/${b.dataset.del}`), "Registro quitado"); vistaPeriodo();
  }));
  $("#pegar-btn").onclick = async () => {
    const r = await intentar(() => api("POST", `/api/periodos/${E.pid}/pegar`, { tipo: t, texto: $("#pegar-txt").value }));
    toast(`${r.creados} fila(s) cargadas` + (r.errores.length ? `, ${r.errores.length} con error` : ""), r.errores.length > 0);
    if (r.errores.length) await avisar(r.errores.join("\n"), { titulo: "Filas con error" });
    vistaPeriodo();
  };
  if (E.resaltar?.id) { const tr = $(`tr[data-id="${E.resaltar.id}"]`); if (tr) { tr.classList.add("resaltado"); tr.scrollIntoView({ block: "center" }); } E.resaltar = null; }
}
function selCursos(id, val) {
  return `<select id="${id}" data-placeholder="Seleccione el curso"><option value="">—</option>${E.estado.cursos.map((c) => `<option ${c === val ? "selected" : ""}>${c}</option>`).join("")}</select>`;
}
function control(k, tipo, val) {
  if (tipo === "cursos") return selCursos("f-" + k, val);
  if (tipo?.startsWith("lista:")) {
    const ops = E.estado.listas[tipo.slice(6)] || [];
    return `<select id="f-${k}" data-placeholder="Seleccione de la lista oficial"><option value="">—</option>${ops.map((o) => `<option ${o === val ? "selected" : ""}>${esc(o)}</option>`).join("")}</select>`;
  }
  if (tipo?.startsWith("sug:")) {
    // Campo libre con sugerencias en chips (en lugar de la lista nativa del navegador)
    return `<input id="f-${k}" autocomplete="off" value="${esc(val ?? "")}" placeholder="Escriba o elija una sugerencia">
      <div class="sugerencias">${tipo.slice(4).split("|").map((o) => `<button type="button" class="sugerencia" data-para="f-${k}" data-sug="${esc(o)}">${esc(o)}</button>`).join("")}</div>`;
  }
  return `<input id="f-${k}" autocomplete="off" value="${esc(val ?? "")}">`;
}
async function autocompletar() {
  const di = $("#f-di").value.trim(); if (!di) return;
  try {
    const r = await api("GET", `/api/estudiante?di=${encodeURIComponent(di)}`);
    if (!r.nombres) return;
    if (!$("#f-nombres").value) $("#f-nombres").value = r.nombres;
    if (!$("#f-codigo").value) $("#f-codigo").value = r.codigo || "";
    if (!$("#f-curso").value) {
      $("#f-curso").value = (r.tipo === "cambio" ? r.curso_destino : r.curso) || "";
      $("#f-curso").dispatchEvent(new Event("selector:sync"));
    }
    const nac = $("#f-nacionalidad"); if (nac && !nac.value && r.nacionalidad) nac.value = r.nacionalidad;
    toast("Datos del estudiante encontrados en registros anteriores");
  } catch (_) { /* sin datos previos */ }
}
async function guardarNovedad() {
  const datos = { tipo: E.tipo, di: $("#f-di").value, fecha: $("#f-fecha").value, codigo: $("#f-codigo").value,
                  curso: $("#f-curso").value, nombres: $("#f-nombres").value };
  for (const [k] of CAMPOS[E.tipo]) datos[k] = $("#f-" + k)?.value ?? "";
  const url = E.editando ? `/api/periodos/${E.pid}/novedades/${E.editando}` : `/api/periodos/${E.pid}/novedades`;
  await intentar(() => api(E.editando ? "PUT" : "POST", url, datos), E.editando ? "Registro actualizado" : "Registro agregado");
  E.editando = null;
  vistaPeriodo();
}

