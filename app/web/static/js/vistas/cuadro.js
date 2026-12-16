"use strict";
// ---------- Cuadro
function pestCuadro() {
  const d = E.periodo, p = d.periodo, ed = d.editable, enero = p.mes === 1;
  const ref = d.anterior ? esc(d.anterior.etiqueta) : "mes anterior";
  const cols = ["D", "E", "F", "G", "H", "I", "J"];
  const nombres = { D: "Ant. pend.", E: "Repit.", F: "Ingresos", G: "Retiros", H: "Desert.", I: "Reprob.", J: "Cambio" };
  $("#contenido").innerHTML = `
  <div class="panel">
    ${p.origen === "importado" ? "" : `<p class="sub">${enero
      ? `<b>Enero:</b> digite los matriculados iniciales del año por curso (0 si el curso no existe). La columna «${ref}» es solo referencia: los cursos cambian de un año a otro.`
      : `Los matriculados se toman del TOTAL de ${ref}. Solo cámbielos si hay una razón y escriba la justificación.`}
      Las columnas D a J se calculan solas a partir de las novedades. E (repitentes) e I (reprobados) no suman al TOTAL.</p>`}
    <div class="herramientas">
      ${ed && enero && d.anterior ? `<button class="btn sec chico" id="copiar-ant">Copiar TOTAL de ${ref} como matriculados</button>` : ""}
      ${p.origen === "importado" ? "" : `<label class="casilla"><input type="checkbox" id="ver-conc" ${E.verConciliacion ? "checked" : ""}> Conciliación con SIMAT / Syscolegios</label>`}
    </div>
    <div class="tabla-scroll"><table class="cuadro">
      <thead><tr><th>Curso</th><th class="num">Matriculados (C)</th>${p.origen === "importado" ? "" : '<th>Origen</th>'}
        ${cols.map((c) => `<th class="num" title="${c}">${nombres[c]} (${c})</th>`).join("")}<th class="num">TOTAL (K)</th>
        ${p.origen === "importado" ? "" : `<th class="num">${enero ? "Ref. " : ""}${ref}</th>`}
        ${E.verConciliacion ? '<th class="num">SIMAT</th><th class="num">Syscolegios</th>' : ""}
        ${p.origen === "importado" ? "" : "<th>Justificación (si cambia C)</th>"}</tr></thead>
      <tbody>${E.estado.cursos.map((cu) => filaCuadro(cu, d.cuadro[cu], cols, ed, enero)).join("")}</tbody>
      <tfoot><tr class="total"><td>TOTAL</td><td class="num">${d.total.C}</td>${p.origen === "importado" ? "" : "<td></td>"}
        ${cols.map((c) => `<td class="num">${d.total[c]}</td>`).join("")}<td class="num">${d.total.K}</td>
        ${p.origen === "importado" ? "" : `<td class="num">${sumaRef(d)}</td>`}${E.verConciliacion ? "<td></td><td></td>" : ""}${p.origen === "importado" ? "" : "<td></td>"}</tr></tfoot>
    </table></div>
    ${ed ? '<div class="acciones"><button class="btn" id="guardar-c">Guardar matriculados</button></div>' : ""}
  </div>`;
  const vc = $("#ver-conc"); if (vc) vc.onchange = () => { E.verConciliacion = vc.checked; pestCuadro(); };
  const cp = $("#copiar-ant");
  if (cp) cp.onclick = () => $$("input[data-c]").forEach((i) => { const k = d.cuadro[i.dataset.c].K_mes_anterior; if (k !== null && k !== undefined) i.value = k; });
  const g = $("#guardar-c"); if (g) g.onclick = guardarMatriculas;
  if (E.resaltar?.curso) { const tr = $(`tr[data-curso="${E.resaltar.curso}"]`); if (tr) { tr.classList.add("resaltado"); tr.scrollIntoView({ block: "center" }); } E.resaltar = null; }
}
function sumaRef(d) { let s = 0, hay = false; for (const c of Object.values(d.cuadro)) if (c.K_mes_anterior !== null && c.K_mes_anterior !== undefined) { s += c.K_mes_anterior; hay = true; } return hay ? s : "—"; }
function filaCuadro(cu, c, cols, ed, enero) {
  const imp = c.C_fuente === "importado";
  const valC = c.C_manual ?? "";
  const ph = c.C_auto ?? "";
  const origen = { "mes anterior": "Mes anterior", manual: "Manual", congelado: "Mes anterior", pendiente: "Pendiente", importado: "" }[c.C_fuente];
  return `<tr data-curso="${cu}"><td><b>${cu}</b></td>
    <td class="num">${imp || !ed ? (c.C ?? "—") : `<input class="num" data-c="${cu}" value="${valC}" placeholder="${ph}" inputmode="numeric">`}</td>
    ${imp ? "" : `<td class="nota">${origen}</td>`}
    ${cols.map((k) => `<td class="num calc">${c[k] || ""}</td>`).join("")}
    <td class="num k ${c.K < 0 ? "neg" : ""}">${c.C === null ? "—" : c.K}</td>
    ${imp ? "" : `<td class="num nota">${c.K_mes_anterior ?? "—"}</td>`}
    ${E.verConciliacion ? `<td class="num"><input class="num" data-simat="${cu}" value="${c.simat ?? ""}" ${ed ? "" : "disabled"}></td><td class="num"><input class="num" data-sys="${cu}" value="${c.syscolegios ?? ""}" ${ed ? "" : "disabled"}></td>` : ""}
    ${imp ? "" : `<td>${ed ? `<input class="just" data-j="${cu}" value="${esc(c.justificacion ?? "")}" ${enero ? 'placeholder="(no aplica en enero)"' : ""}>` : esc(c.justificacion ?? "")}</td>`}</tr>`;
}
async function guardarMatriculas() {
  const d = E.periodo;
  const datos = E.estado.cursos.map((cu) => {
    const c = d.cuadro[cu];
    const v = $(`input[data-c="${cu}"]`)?.value.trim() ?? "";
    const simat = $(`input[data-simat="${cu}"]`), sys = $(`input[data-sys="${cu}"]`);
    return { curso: cu, valor: v === "" ? null : v, justificacion: $(`input[data-j="${cu}"]`)?.value ?? "",
             simat: simat ? simat.value : c.simat, syscolegios: sys ? sys.value : c.syscolegios };
  });
  await intentar(() => api("POST", `/api/periodos/${E.pid}/matriculas`, { datos }), "Matriculados guardados");
  vistaPeriodo();
}

