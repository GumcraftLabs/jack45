# Releases y firma de código

Los asistentes de instalación que se publican salen de `.github/workflows/release.yml`, no de un equipo personal. Así SignPath Foundation puede comprobar que el ejecutable de Windows se compiló desde este repositorio antes de firmarlo. La política pública está en <https://gumcraftlabs.github.io/jack45/firma/>.

## Publicar una versión

1. Sube la versión en `Cargo.toml` (`[workspace.package] version`), regenera los avisos si hace falta (`scripts/avisos.py`) y haz commit en `main`.
2. Espera a que pasen las pruebas de GitHub, también las de Windows.
3. Crea y empuja la etiqueta:

   ```bash
   git tag v0.6.0 && git push gumcraftlabs v0.6.0
   ```

4. El flujo «Release» compila los dos asistentes, pide la firma del de Windows a SignPath y espera la aprobación manual (hasta 24 horas).
5. Deja un release en **borrador** con `jack45-setup`, `Jack45-Setup.exe` y `SHA256SUMS`. Revísalo en GitHub y publícalo a mano.

Si la etiqueta no coincide con la versión de `Cargo.toml`, el flujo se detiene antes de compilar.

Para probar sin crear un release: Actions, «Release», «Run workflow». Los ejecutables quedan como artefactos de esa ejecución.

## Conectar SignPath

Mientras falten estos datos, el flujo deja el `.exe` sin firmar, igual que `scripts/package.sh`.

Cuando SignPath Foundation apruebe el proyecto:

1. En SignPath, crea (o revisa) el proyecto `jack45`, con el repositorio `GumcraftLabs/jack45` como origen confiable y el conector de GitHub Actions.
2. La configuración de artefacto debe exigir los metadatos del ejecutable: `ProductName` = `Jack45` y `ProductVersion` igual en todos los archivos. `crates/jack45-app/build.rs` ya los escribe.
3. La política de firma `release-signing` debe pedir aprobación manual.
4. En GitHub, Settings > Secrets and variables > Actions:
   - secreto `SIGNPATH_API_TOKEN`: el token de un usuario de CI de SignPath con permiso de envío. Nunca va en el repositorio;
   - variable `SIGNPATH_ORGANIZATION_ID`: el ID de la organización en SignPath.
   - Solo si los nombres no son los de arriba: `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG` y `SIGNPATH_ARTIFACT_CONFIGURATION_SLUG`.
5. Lanza «Run workflow» para probar. El resumen de la ejecución dice si el ejecutable salió firmado.

Cuando el primer release firmado esté publicado, quita de la política de firma (`web/src/i18n/copy.ts`) y de los README el aviso de que la postulación está en curso.

## Requisitos de SignPath Foundation que dependen del equipo

- Verificación en dos pasos en GitHub y en SignPath para toda cuenta con acceso.
- Revisar cada cambio propuesto por otra persona antes de unirlo.
- Aprobar a mano cada firma.
- No firmar binarios de otros proyectos.

Las condiciones completas están en <https://signpath.org/terms> (revisadas el 2026-12-26).
