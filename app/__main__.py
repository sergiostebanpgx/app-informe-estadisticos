"""Inicio de la herramienta: levanta el servidor local y abre el navegador."""
from __future__ import annotations

import argparse
import threading
import webbrowser

from .web.servidor import servir


def main():
    ap = argparse.ArgumentParser(description="Estadístico de matrículas F-COL-31 – Colegio Las Margaritas IED")
    ap.add_argument("--puerto", type=int, default=8765)
    ap.add_argument("--sin-navegador", action="store_true")
    args = ap.parse_args()
    url = f"http://127.0.0.1:{args.puerto}/"
    try:
        srv = servir(args.puerto)
    except OSError:
        # Ya hay una instancia abierta: se usa esa en lugar de levantar otra.
        print(f"La herramienta ya está abierta en {url}")
        if not args.sin_navegador:
            webbrowser.open(url)
        return
    print(f"Estadístico F-COL-31 en {url}  (cierre esta ventana para salir)")
    if not args.sin_navegador:
        threading.Timer(1.0, lambda: webbrowser.open(url)).start()
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        srv.server_close()


if __name__ == "__main__":
    main()
