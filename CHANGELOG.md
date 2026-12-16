# Changelog

## Sin publicar

## 0.0.6 (2026-12-16)

- **Proceso del agente en el chat.** Tras enviar un mensaje aparece el bloque «Pensando/Proceso» como en la app Tauri: razonamiento en vivo y cada acción que ejecuta el agente, con su estado.
- **Adjuntar archivos.** Botón «+» que abre el selector del sistema (`zenity`, `kdialog` o `yad` en Linux, `osascript` en macOS, PowerShell en Windows). El archivo se ve como chip con «Quitar», se puede enviar sin texto y se rechaza al instante si está vacío o pesa más de 10 MB.
- **Archivos devueltos por el agente.** Tarjeta con el nombre y botón para guardarlo en Descargas, sin pisar archivos existentes.
- **Edición 2024** de Rust (workspace y `hive-media`).
- Pendiente: probar visualmente; el selector requiere una herramienta de diálogo instalada en Linux.

