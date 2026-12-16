"use strict";
/* Interfaz del Estadístico F-COL-31. Habla con la API local (servidor.py). */

const E = { estado: null, vista: "periodos", pid: null, pestana: "cuadro", tipo: "ingreso", periodo: null,
            editando: null, verConciliacion: false, validacion: null, resaltar: null };

// ------------------------------------------------------------------ utilidades
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = (v) => String(v ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const fechaTxt = (iso) => { if (!iso) return ""; const [a, m, d] = String(iso).slice(0, 10).split("-"); return d ? `${d}-${m}-${a}` : iso; };
const MESES = () => E.estado.meses.map((m) => m[0] + m.slice(1).toLowerCase());

async function api(metodo, url, cuerpo) {
  const r = await fetch(url, { method: metodo, headers: { "Content-Type": "application/json" },
                               body: cuerpo === undefined ? undefined : JSON.stringify(cuerpo) });
  const datos = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(datos.error || `Error ${r.status}`);
  return datos;
}
function toast(msg, error = false) {
  const t = $("#toast"); t.textContent = msg; t.className = "toast" + (error ? " error" : "");
  clearTimeout(toast._t); toast._t = setTimeout(() => t.classList.add("oculto"), error ? 7000 : 3500);
}
function bloquear(texto) { $("#bloqueo-texto").textContent = texto; $("#bloqueo").classList.remove("oculto"); }
function desbloquear() { $("#bloqueo").classList.add("oculto"); }
async function intentar(fn, msgOk) {
  try { const r = await fn(); if (msgOk) toast(msgOk); return r; }
  catch (e) { toast(e.message, true); throw e; }
}

// ------------------------------------------------------------------ arranque y navegación
async function cargarEstado() {
  E.estado = await api("GET", "/api/estado");
  const g = $("#aviso-global");
  if (E.estado.plantilla !== true) {
    g.className = "aviso error"; g.textContent = "No se pudo preparar el formato oficial: " + E.estado.plantilla;
  } else g.className = "aviso oculto";
  $("#nombre-colegio").textContent = `Colegio ${titulo(E.estado.config.colegio_nombre)} IED`;
  if (E.estado.version) $("#version-app").textContent = "v" + E.estado.version;
  const nueva = $("#version-nueva");
  if (nueva) {
    nueva.textContent = E.estado.version_disponible ? `Hay una versión nueva (${E.estado.version_disponible}): cierre y vuelva a abrir el programa para instalarla.` : "";
    nueva.classList.toggle("oculto", !E.estado.version_disponible);
  }
}
const titulo = (s) => String(s || "").toLowerCase().replace(/(^|\s)\S/g, (c) => c.toUpperCase());

$$("[data-vista]").forEach((b) => b.addEventListener("click", (ev) => {
  ev.preventDefault();
  document.body.classList.toggle("menu-abierto", false);
  ir(b.dataset.vista);
}));
$("[data-abrir-menu]").addEventListener("click", () => document.body.classList.toggle("menu-abierto"));
$("[data-cerrar-menu]").addEventListener("click", () => document.body.classList.toggle("menu-abierto", false));
(() => {
  const t = new Date().toLocaleDateString("es-CO", { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  $("#barra-fecha").textContent = t.charAt(0).toUpperCase() + t.slice(1);
})();
async function ir(vista, pid) {
  E.vista = vista; if (pid !== undefined) E.pid = pid;
  $$(".menu__enlace").forEach((b) => b.classList.toggle("es-activo", b.dataset.vista === (vista === "periodo" ? "periodos" : vista)));
  window.scrollTo(0, 0);
  await cargarEstado();
  if (vista === "periodos") return vistaPeriodos();
  if (vista === "periodo") return vistaPeriodo();
  if (vista === "comparar") return vistaComparar();
  if (vista === "config") return vistaConfig();
}

