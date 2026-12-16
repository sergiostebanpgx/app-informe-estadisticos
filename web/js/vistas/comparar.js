"use strict";
// ------------------------------------------------------------------ COMPARAR
async function vistaComparar() {
  const ps = E.estado.periodos;
  const serie = await api("GET", "/api/serie");
  const max = Math.max(1, ...serie.map((s) => s.K));
  $("#app").innerHTML = `
  <h1>Histórico y comparación</h1>
  <div class="panel"><h2>Evolución del total de matriculados</h2>
    ${serie.length ? `<div class="tabla-scroll"><table class="tabla-serie"><thead><tr><th>Período</th><th>Estado</th><th class="num">Matric. (C)</th><th class="num">Ingresos</th><th class="num">Retiros</th><th class="num">Desert.</th><th class="num">TOTAL</th><th style="width:40%"></th></tr></thead>
    <tbody>${serie.map((s) => `<tr><td>${esc(s.etiqueta)}</td><td><span class="etq ${s.estado}">${s.estado}</span></td><td class="num">${s.C}</td><td class="num">${s.F}</td><td class="num">${s.G}</td><td class="num">${s.H}</td><td class="num"><b>${s.K}</b></td>
      <td><div class="mini-barra" style="width:${(100 * s.K / max).toFixed(1)}%"></div></td></tr>`).join("")}</tbody></table></div>` : '<p class="nota">Sin períodos.</p>'}
  </div>
  <div class="panel"><h2>Comparar dos períodos por curso</h2>
    <div class="fila">
      <div class="campo"><label>Período A</label><select id="cmp-a">${ps.map((p, i) => `<option value="${p.id}" ${i === 1 ? "selected" : ""}>${esc(p.etiqueta)}</option>`).join("")}</select></div>
      <div class="campo"><label>Período B</label><select id="cmp-b">${ps.map((p, i) => `<option value="${p.id}" ${i === 0 ? "selected" : ""}>${esc(p.etiqueta)}</option>`).join("")}</select></div>
      <button class="btn" id="cmp-btn" ${ps.length < 2 ? "disabled" : ""}>Comparar</button>
    </div><div id="cmp-res" style="margin-top:12px"></div>
  </div>`;
  $("#cmp-btn").onclick = async () => {
    const r = await intentar(() => api("GET", `/api/comparar?a=${$("#cmp-a").value}&b=${$("#cmp-b").value}`));
    const dif = (v) => v > 0 ? `<span class="dif-pos">+${v}</span>` : v < 0 ? `<span class="dif-neg">${v}</span>` : "0";
    $("#cmp-res").innerHTML = `<div class="tabla-scroll"><table class="tabla-comparacion"><thead>
      <tr><th rowspan="2">Curso</th><th class="num grupo" colspan="2">${esc(r.a)}</th><th class="num grupo" colspan="6">${esc(r.b)}</th><th class="num" rowspan="2">Variación del TOTAL</th></tr>
      <tr><th class="num" title="Matriculados">Matric.</th><th class="num">TOTAL</th><th class="num" title="Matriculados">Matric.</th>
      <th class="num" title="Ingresos">Ingr.</th><th class="num" title="Retiros">Retir.</th><th class="num" title="Desertores">Deser.</th><th class="num" title="Cambio de curso">Camb.</th>
      <th class="num">TOTAL</th></tr></thead>
      <tbody>${r.filas.map((f) => `<tr><td><b>${f.curso}</b></td><td class="num">${f.a.C ?? "—"}</td><td class="num">${f.a.K}</td><td class="num">${f.b.C ?? "—"}</td>
        <td class="num">${f.b.F || ""}</td><td class="num">${f.b.G || ""}</td><td class="num">${f.b.H || ""}</td><td class="num">${f.b.J || ""}</td>
        <td class="num"><b>${f.b.K}</b></td><td class="num">${dif(f.variacion)}</td></tr>`).join("")}</tbody>
      <tfoot><tr class="total"><td>TOTAL</td><td class="num">${r.total_a.C}</td><td class="num">${r.total_a.K}</td><td class="num">${r.total_b.C}</td><td class="num">${r.total_b.F}</td>
        <td class="num">${r.total_b.G}</td><td class="num">${r.total_b.H}</td><td class="num">${r.total_b.J}</td><td class="num">${r.total_b.K}</td><td class="num">${dif(r.variacion_total)}</td></tr></tfoot></table></div>`;
  };
}

