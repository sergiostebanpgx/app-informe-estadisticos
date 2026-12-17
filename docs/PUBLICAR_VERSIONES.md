# Publicar una versión de Informe Estadístico

El repositorio es para desarrollar; **GitHub Releases es el canal de distribución**. Los equipos nunca clonan el repositorio ni necesitan Git: reciben la versión compilada, firmada y verificada desde la propia aplicación.

## Resumen
```powershell
# 1. Anote los cambios en CHANGELOG.md, en la sección «## [Sin publicar]»
# 2. Publique (sube la versión, revisa, hace commit, etiqueta y push)
.\scripts\publicar.ps1 -Version 1.1.1
# 3. Siga el avance en GitHub ▸ Actions ▸ «Publicar versión» (unos 10 minutos)
```
Al terminar, la Release `v1.1.1` aparece como «Latest» y los equipos instalados la descargan en las siguientes horas, o en cuanto alguien pulse «Buscar actualizaciones».

## Versionado (SemVer)
| Cambio | Ejemplo | Cuándo |
|---|---|---|
| Parche | 1.1.0 → 1.1.**1** | Correcciones que no cambian cómo se usa |
| Menor | 1.1.1 → 1.**2**.0 | Funciones nuevas, compatibles con los datos existentes |
| Mayor | 1.2.0 → **2**.0.0 | Algo exige acción de la usuaria (reinstalar, migrar datos) |
| Preliminar | 1.2.0-**beta.1** | Para probar en un equipo: se publica como *prerelease* y **no llega a los equipos** |

La versión vive en `Cargo.toml` y la etiqueta debe coincidir (`v` + versión). Si no coincide, el flujo se detiene antes de compilar. `cargo build` sin la publicación produce `x.y.z-dev`, que nunca se actualiza sola.

## Qué hace GitHub Actions
`ci.yml`: en cada push a `main` y en cada PR revisa formato, lints y pruebas. No publica nada.

`publicar.yml`, al subir una etiqueta `vX.Y.Z`:
1. Comprueba que la etiqueta coincida con `Cargo.toml` y que `CHANGELOG.md` tenga la sección.
2. `cargo fmt --check`, `cargo clippy -D warnings` y `cargo test`.
3. Compila `InformeEstadistico.exe` con la versión (y la comprueba en Propiedades → Detalles).
4. Compila el instalador (Inno Setup).
5. **Prueba el instalador** en la máquina de GitHub: instala en silencio, revisa archivos, accesos y versión registrada, lo repara, revisa que no se duplique la entrada en Aplicaciones y lo desinstala.
6. Arma las notas desde el CHANGELOG, más compatibilidad, instrucciones y SHA-256.
7. Genera `actualizacion.json` (versión, notas, compatibilidad, tamaño y SHA-256 del instalador) y lo **firma** con el secreto `FIRMA_ACTUALIZACIONES`. Comprueba la firma con la clave pública incluida en el programa: si no corresponde, falla.
8. Crea la Release con: `InformeEstadistico-instalador.exe`, `actualizacion.json`, `actualizacion.json.sig`, `SHA256SUMS.txt`, y `InformeEstadistico.exe` + `.sha256` (para las 1.0.x).

Si algún paso falla, no se publica nada y ningún equipo recibe esa versión. Para reintentar, corrija, haga commit y vuelva a etiquetar con un parche nuevo, o re-ejecute el flujo desde Actions si el fallo fue externo.

## Clave de firma de las actualizaciones (importante)
- **Pública:** `src/actualizacion/manifiesto.rs` (`CLAVE_PUBLICA`). Va dentro del programa.
- **Privada:** la clave de 32 bytes en base64. Vive en dos sitios, **nunca en el repositorio**:
  1. el secreto `FIRMA_ACTUALIZACIONES` del repositorio (GitHub ▸ Settings ▸ Secrets and variables ▸ Actions);
  2. un respaldo fuera de línea de quien mantiene la herramienta. Hoy está en `%USERPROFILE%\.claves\informe-estadistico-firma-actualizaciones.txt`, segunda línea. Guárdelo además en un gestor de contraseñas.

Para cargar o reponer el secreto:
```powershell
(Get-Content $HOME\.claves\informe-estadistico-firma-actualizaciones.txt)[1] | gh secret set FIRMA_ACTUALIZACIONES
```

**Si la clave privada se pierde**, las instalaciones existentes no aceptarán versiones nuevas: solo confían en su clave. Habría que generar otra (`cargo run --example firmar_version -- generar-clave`), cambiar `CLAVE_PUBLICA`, publicar y **reinstalar a mano** en cada equipo (los datos se conservan). **Si se filtra**, haga lo mismo cuanto antes.

## Firma digital del ejecutable (Authenticode): evaluación
- **Qué resuelve:** el aviso de SmartScreen («Windows protegió su PC») en la **primera** instalación, y que el editor aparezca como verificado. Las actualizaciones no lo muestran, porque las descarga el programa y no el navegador.
- **Qué no cambia:** la seguridad de las actualizaciones ya la da la firma Ed25519 del manifiesto, que es gratuita y no depende de una CA.
- **Opciones:** Azure Trusted Signing (unos 10 USD/mes, requiere verificación de identidad; es la más simple desde GitHub Actions), un certificado OV de una CA (≈ 200–400 USD/año; SmartScreen gana reputación con el tiempo) o EV (más caro, con reputación inmediata).
- **Cómo se añadiría:** un paso en `publicar.yml` después de «Compilar el ejecutable» que firme `dist\InformeEstadistico.exe` con `signtool sign /fd SHA256 /tr <TSA> /td SHA256 …` (o la acción `azure/trusted-signing-action`), y `SignTool=` en el `.iss` para firmar el instalador y el desinstalador. Recomendación: hacerlo si el programa se va a instalar en más equipos.

## Instalar, desinstalar y versiones de prueba
Para usuarios: [INSTALACION_Y_ACTUALIZACIONES.md](INSTALACION_Y_ACTUALIZACIONES.md). Para probar una versión antes de publicarla, use una preliminar (`-Version 1.2.0-beta.1`): queda en Releases para descargarla a mano y no llega a los equipos.
