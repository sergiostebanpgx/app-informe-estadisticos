"use strict";
/* Arranque: abre la lista de períodos. */
ir("periodos").catch((e) => { $("#app").innerHTML = `<div class="aviso error">${esc(e.message)}</div>`; });
// Resultado de la última actualización (se muestra una sola vez) y aviso de versiones nuevas
api("GET", "/api/actualizaciones").then(async (a) => {
  if (a.resultado) {
    await avisar(a.resultado.mensaje, { titulo: a.resultado.exito ? "Actualización completada" : "La actualización no se completó" });
    api("POST", "/api/actualizaciones/resultado", {}).catch(() => {});
  }
  if (a.fase === "lista" && a.disponible) vigilarActualizaciones.avisada = a.disponible.version;
}).catch(() => {}).finally(() => setTimeout(vigilarActualizaciones, 6000));
$("#version-nueva").addEventListener("click", () => ir("acerca"));
$("#version-nueva").addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); ir("acerca"); } });
