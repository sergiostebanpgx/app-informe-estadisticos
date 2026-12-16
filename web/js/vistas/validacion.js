"use strict";
// ---------- Validación
function pestValidacion() {
  const v = E.validacion;
  $("#contenido").innerHTML = `<div class="panel">
    <h2>Resultado de la validación</h2>
    ${!v.length ? '<div class="aviso ok">Sin errores ni advertencias. Puede generar el archivo.</div>' :
      `<p class="sub">Los <b>errores</b> impiden generar el archivo. Las <b>advertencias</b> deben revisarse y, si aplica, soportarse.</p>
      <div class="tabla-scroll"><table class="tabla-validacion"><thead><tr><th>Tipo</th><th>Regla</th><th>Hoja</th><th>Celda</th><th>Campo</th><th>Valor encontrado</th><th>Qué se incumple</th><th>Qué corregir</th><th></th></tr></thead>
      <tbody>${v.map((x, i) => `<tr><td><span class="etq ${x.severidad}">${x.severidad}</span></td><td>${x.codigo}</td><td>${esc(x.hoja)}</td><td>${esc(x.celda)}</td>
        <td>${esc(x.campo)}</td><td>${esc(x.valor)}</td><td>${esc(x.regla)}</td><td>${esc(x.correccion)}</td>
        <td>${x.ref?.vista ? `<button class="btn chico sec" data-ir="${i}">Ir</button>` : ""}</td></tr>`).join("")}</tbody></table></div>`}
    <p class="nota">Las celdas del detalle corresponden a su posición en el archivo que se generará (ya ordenado por curso y apellidos).</p>
  </div>`;
  $$("[data-ir]").forEach((b) => (b.onclick = () => {
    const r = v[+b.dataset.ir].ref;
    if (r.vista === "config") return ir("config");
    E.pestana = r.vista; if (r.tipo) E.tipo = r.tipo; E.resaltar = r; vistaPeriodo();
  }));
}

