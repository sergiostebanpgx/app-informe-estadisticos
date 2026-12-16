"use strict";
/* Arranque: abre la lista de períodos. */
ir("periodos").catch((e) => { $("#app").innerHTML = `<div class="aviso error">${esc(e.message)}</div>`; });
