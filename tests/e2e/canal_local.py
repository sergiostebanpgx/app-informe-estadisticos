"""Canal de publicaciones local para las pruebas de extremo a extremo del actualizador.

Sirve la misma estructura de direcciones que GitHub Releases:
  /releases/latest/download/<archivo>    -> <carpeta>/<última>/<archivo>
  /releases/download/v<versión>/<archivo> -> <carpeta>/v<versión>/<archivo>
La "última" es la etiqueta escrita en <carpeta>/latest.txt. Admite Range (descargas reanudables).

Modo (archivo <carpeta>/modo.txt, se lee en cada petición):
  normal  - responde normalmente
  caido   - responde 503 a todo (GitHub no disponible)
  cortar  - la próxima descarga de un .exe se corta a la mitad (luego vuelve a normal)

Uso: python canal_local.py <carpeta> <puerto>
"""
import http.server
import os
import sys
import threading

CARPETA = os.path.abspath(sys.argv[1])
PUERTO = int(sys.argv[2])
cerrojo = threading.Lock()


def leer(nombre, defecto=""):
    try:
        with open(os.path.join(CARPETA, nombre), encoding="utf-8-sig") as f:
            return f.read().strip()
    except OSError:
        return defecto


class Manejador(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        rango = self.headers.get("Range") or "-"
        sys.stdout.write("%s %s rango=%s\n" % (self.command, self.path, rango))
        sys.stdout.flush()

    def responder(self, codigo, cuerpo=b"", extra=None):
        self.send_response(codigo)
        self.send_header("Content-Length", str(len(cuerpo)))
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(cuerpo)

    def do_GET(self):
        modo = leer("modo.txt", "normal")
        if modo == "caido":
            return self.responder(503, b"Servicio no disponible")
        partes = self.path.split("?")[0].strip("/").split("/")
        if partes[:3] == ["releases", "latest", "download"] and len(partes) == 4:
            etiqueta, archivo = leer("latest.txt"), partes[3]
        elif partes[:2] == ["releases", "download"] and len(partes) == 4:
            etiqueta, archivo = partes[2], partes[3]
        else:
            return self.responder(404, b"no")
        ruta = os.path.join(CARPETA, etiqueta, archivo)
        if not etiqueta or not os.path.isfile(ruta) or ".." in archivo:
            return self.responder(404, b"no")
        with open(ruta, "rb") as f:
            datos = f.read()
        desde = 0
        rango = self.headers.get("Range")
        if rango and rango.startswith("bytes="):
            desde = int(rango[6:].split("-")[0] or 0)
            if desde >= len(datos):
                return self.responder(416)
        if archivo.endswith(".exe") and modo == "cortar":
            with cerrojo:
                with open(os.path.join(CARPETA, "modo.txt"), "w", encoding="utf-8") as f:
                    f.write("normal")
            mitad = datos[: len(datos) // 2]
            self.send_response(200)
            self.send_header("Content-Length", str(len(datos)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(mitad)
            self.wfile.flush()
            self.close_connection = True
            return
        if desde:
            cuerpo = datos[desde:]
            return self.responder(206, cuerpo, {"Content-Range": "bytes %d-%d/%d" % (desde, len(datos) - 1, len(datos))})
        self.responder(200, datos)


if __name__ == "__main__":
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", PUERTO), Manejador)
    print("Canal local en http://127.0.0.1:%d/releases sirviendo %s" % (PUERTO, CARPETA), flush=True)
    srv.serve_forever()
