"use strict";
// ---------- Generar, enviar y cerrar
// Flujo: Borrador (V0) → Generar Excel → Enviar a revisión → (ajustes → V1 borrador …) → Aprobar y cerrar (PDF)
function pestGenerar() {
  const d = E.periodo, p = d.periodo, g = d.generacion;
  const nErr = E.validacion.filter((v) => v.severidad === "error").length;
  const nAdv = E.validacion.length - nErr;
  const vig = g && g.vigente;
  const enviada = d.versiones_cerradas.find((v) => v.version === p.version);
  const paso = p.estado === "borrador" ? (vig ? 2 : 1) : p.estado === "enviado" ? 3 : 4;
  const pasoHtml = (n, titulo, texto) => `<li class="paso ${paso > n ? "es-hecho" : paso === n ? "es-actual" : ""}">
      <span class="paso__numero">${paso > n ? "✓" : n}</span><span><strong>${titulo}</strong><small>${texto}</small></span></li>`;
  $("#contenido").innerHTML = `
  <ol class="pasos-flujo">
    ${pasoHtml(1, `Generar Excel V${p.version}`, "Se diligencia el formato oficial y se verifica.")}
    ${pasoHtml(2, "Enviar a revisión", "La versión queda congelada mientras la revisan.")}
    ${pasoHtml(3, "Aprobar y cerrar", "Se genera el PDF definitivo y el mes se cierra.")}
  </ol>

  ${p.estado === "borrador" ? `<div class="panel">
    <h2>${vig ? "Excel listo" : "Generar el Excel"} · versión V${p.version}</h2>
    <p class="sub">${vig ? "El Excel corresponde a los datos actuales. Revíselo y envíelo; si cambia algún dato, se genera de nuevo automáticamente al enviar."
      : "Se diligencia una copia del formato oficial F-COL-31 V3 solo con las tablas que tienen información, en blanco y negro, y se verifica antes de entregarlo."}</p>
    ${nErr ? `<div class="aviso error">Hay ${nErr} error(es) de validación. Corríjalos antes de generar.</div>` : nAdv ? `<div class="aviso adv">Hay ${nAdv} advertencia(s). Revíselas en la pestaña Validación.</div>` : ""}
    <div class="acciones">
      <button class="btn ${vig ? "sec" : ""}" id="btn-generar" ${nErr ? "disabled" : ""}>${vig ? "Generar de nuevo" : `Generar Excel V${p.version}`}</button>
      <button class="btn ${vig ? "" : "sec"}" id="btn-enviar" ${nErr ? "disabled" : ""}>Enviar V${p.version} a revisión</button>
    </div>
    <p class="nota">«Enviar» genera el Excel si hace falta y congela la versión: así se conserva exactamente lo que se envió.</p>
    <div id="res-gen"></div>
  </div>` : ""}

  ${p.estado === "enviado" ? `<div class="panel">
    <h2>V${p.version} enviada a revisión <span class="etq advertencia">en revisión</span></h2>
    <p class="sub">Enviada el ${esc((enviada?.fecha_cierre || "").replace("T", " ").slice(0, 16))}. Según la respuesta de la oficina central:</p>
    <div class="decision">
      <div class="decision__opcion">
        <h3>Piden ajustes</h3>
        <p class="nota">Se abre la versión V${p.version + 1} para corregir. La V${p.version} y su Excel se conservan sin cambios.</p>
        <div class="campo"><label for="motivo">¿Qué ajustes solicitaron?</label><input id="motivo" placeholder="Ej.: corregir el curso de un retiro"></div>
        <button class="btn sec" id="btn-ajustes">Registrar ajustes y abrir V${p.version + 1}</button>
      </div>
      <div class="decision__opcion">
        <h3>La aprobaron</h3>
        <p class="nota">Se genera el PDF definitivo (vertical: Estadístico + Detalle) de la V${p.version} y el mes queda cerrado.</p>
        <button class="btn" id="btn-aprobar">Aprobar, generar PDF y cerrar</button>
      </div>
    </div>
    ${enviada ? botonesArchivo(enviada.archivo, null) : ""}
  </div>` : ""}

  ${p.estado === "cerrado" ? `<div class="panel">
    <h2>${esc(p.etiqueta)} cerrado con la V${p.version} <span class="etq cerrado">cerrado</span></h2>
    <p class="sub">El Excel y el PDF definitivos quedaron guardados y en solo lectura.</p>
    ${enviada ? botonesArchivo(enviada.archivo, enviada.pdf) : ""}
    <details style="margin-top:18px"><summary>¿Piden una corrección después del cierre?</summary>
      <div class="rejilla rejilla--form">
        <div class="campo ancho"><label for="motivo">Motivo de la corrección</label><input id="motivo"></div>
        <div class="campo campo--boton"><button class="btn sec" id="btn-ajustes">Abrir V${p.version + 1}</button></div>
      </div></details>
  </div>` : ""}

  ${g && p.estado === "borrador" ? `<div class="panel">
    <h2>Último Excel generado (V${g.version})</h2>
    ${!vig ? '<div class="aviso adv">Los datos cambiaron después de esta generación. Se generará de nuevo al enviar.</div>' : ""}
    <p><b>${esc(g.archivo.split(/[\\/]/).pop())}</b><br><span class="nota">${esc(g.fecha.replace("T", " "))} · Estadístico: ${g.resultado.paginas_estadistico ?? 1} página · Detalle: ${g.resultado.paginas_detalle ?? "?"} página(s) · ${(g.resultado.tablas_detalle || []).length} tabla(s) con información</span></p>
    <ul class="lista-ok">${g.resultado.verificaciones.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>
    ${botonesArchivo(g.archivo, null)}
  </div>` : ""}

  ${d.versiones_cerradas.length ? `<div class="panel"><h2>Historial de versiones</h2>
    <div class="tabla-scroll"><table class="tabla-versiones"><thead><tr><th>Versión</th><th>Enviada</th><th>Estado</th><th>Archivos</th></tr></thead>
    <tbody>${d.versiones_cerradas.map((v) => {
      const estado = v.pdf ? '<span class="etq cerrado">aprobada</span>'
        : (v.version === p.version && p.estado === "enviado") ? '<span class="etq advertencia">en revisión</span>' : '<span class="etq">con ajustes</span>';
      return `<tr><td><b>V${v.version}</b></td><td>${esc(v.fecha_cierre.replace("T", " ").slice(0, 16))}</td><td>${estado}</td>
        <td>${v.archivo ? botonesArchivo(v.archivo, v.pdf, true) : ""}</td></tr>`;
    }).join("")}</tbody></table></div></div>` : ""}`;
  const bg = $("#btn-generar");
  if (bg) bg.onclick = async () => {
    bloquear("Generando el Excel y verificando el formato… (20 a 40 segundos)");
    try {
      const r = await api("POST", `/api/periodos/${E.pid}/generar`, {});
      if (!r.ok) {
        desbloquear();
        $("#res-gen").innerHTML = `<div class="aviso error" style="margin-top:12px">${esc(r.mensaje)}</div>` + tablaFallos(r.validaciones || []);
        return;
      }
      toast("Archivo generado y verificado");
      await vistaPeriodo();
    } catch (e) { toast(e.message, true); } finally { desbloquear(); }
  };
  const be = $("#btn-enviar");
  if (be) be.onclick = async () => {
    const difSy = E.validacion.filter((v) => /^V(2[7-9]|3[0-2])$/.test(v.codigo));
    const aviso = difSy.length ? `ATENCIÓN: hay ${difSy.length} diferencia(s) con Syscolegios sin resolver (pestaña Syscolegios).\n\n` : "";
    if (!(await confirmar(`${aviso}¿Enviar la V${p.version} a revisión? La versión quedará congelada.`, { titulo: "Enviar a revisión", aceptar: `Enviar V${p.version}` }))) return;
    bloquear("Preparando y congelando la versión… (si hay cambios, se genera el Excel)");
    try { await api("POST", `/api/periodos/${E.pid}/enviar`, {}); toast(`V${p.version} enviada a revisión`); await vistaPeriodo(); }
    catch (e) { toast(e.message, true); } finally { desbloquear(); }
  };
  const bk = $("#btn-ajustes");
  if (bk) bk.onclick = async () => {
    const r = await intentar(() => api("POST", `/api/periodos/${E.pid}/ajustes`, { motivo: $("#motivo").value }), `Se abrió la V${p.version + 1}`);
    if (r.aviso) await avisar(r.aviso, { titulo: "Revise los meses siguientes" });
    E.pestana = "novedades"; vistaPeriodo();
  };
  const ba = $("#btn-aprobar");
  if (ba) ba.onclick = async () => {
    if (!(await confirmar(`¿La V${p.version} fue aprobada? Se generará el PDF definitivo y el mes quedará cerrado y congelado.`, { titulo: "Aprobar y cerrar", aceptar: "Aprobar y cerrar" }))) return;
    bloquear("Generando el PDF definitivo…");
    try { await api("POST", `/api/periodos/${E.pid}/aprobar`, {}); toast("Período cerrado y PDF generado"); await vistaPeriodo(); }
    catch (e) { toast(e.message, true); } finally { desbloquear(); }
  };
  $$("[data-abrir-arch]").forEach((b) => (b.onclick = () => intentar(() => api("POST", "/api/abrir", { archivo: b.dataset.abrirArch, carpeta: b.dataset.carpeta === "1" }))));
}
function botonesArchivo(xlsx, pdf, chico) {
  const c = chico ? " chico" : "";
  return `<div class="acciones">
    <button class="btn${c}" data-abrir-arch="${esc(xlsx)}">Abrir Excel</button>
    ${pdf ? `<button class="btn sec${c}" data-abrir-arch="${esc(pdf)}">Abrir PDF</button>` : ""}
    <button class="btn sec${c}" data-abrir-arch="${esc(xlsx)}" data-carpeta="1">Abrir carpeta</button>
    <a class="btn sec${c}" href="/descargar?archivo=${encodeURIComponent(xlsx)}">Descargar</a></div>`;
}
function tablaFallos(v) {
  if (!v.length) return "";
  return `<div class="tabla-scroll"><table><thead><tr><th>Regla</th><th>Hoja</th><th>Celda</th><th>Campo</th><th>Valor</th><th>Problema</th><th>Corrección</th></tr></thead>
    <tbody>${v.map((x) => `<tr><td>${x.codigo}</td><td>${esc(x.hoja)}</td><td>${esc(x.celda)}</td><td>${esc(x.campo)}</td><td>${esc(x.valor)}</td><td>${esc(x.regla)}</td><td>${esc(x.correccion)}</td></tr>`).join("")}</tbody></table></div>`;
}

