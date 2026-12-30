# Changelog

## Sin publicar

## 0.1.13 (2026-12-29)

- **Conectores: buscador y filtros.** Encuentra un conector por su nombre o descripción y filtra por estado y por categoría.
- **Conectores: 49 servicios nuevos,** entre ellos Windsor.ai (Meta Ads, Google Ads, GA4 y más), Klaviyo, Brevo, Metricool, Typeform, WordPress.com, GitLab, Square y Make, y la categoría «Ventas». Con el próximo gateway.
- **Estudio de video: el guion cuenta el tema completo.** Primero planea la historia (pregunta, respuesta, cómo se hace, ejemplo y conclusión) y después las escenas. Si queda corto o una frase no cabe, se corrige solo una vez. Con el próximo gateway.
- **El texto seleccionado y el cursor se ven también en el tema claro.** Antes eran casi invisibles y parecía que los campos no dejaban seleccionar ni copiar.
- **WhatsApp por QR: la app avisa del riesgo** (conexión no oficial; WhatsApp podría suspender el número) antes de crear el canal y antes de vincular. Usarlo o no lo decides tú.
- **Estudio de video: tu voz sigue los labios sonido por sonido,** sin cortes y sin el permiso «Forced Alignment» de ElevenLabs. Con el próximo gateway.
- **Estudio de video: solo habla tu personaje.** Las demás personas de una escena son extras que no hablan, y un personaje agregado dos veces cuenta como uno. Con el próximo gateway.
- **Estudio de video: escribir el guion ya no se corta a los 3 minutos** si el modelo es lento y sigue escribiendo. «Investigar y escribir» también espera más.
- **Estudio de video: eliges cuántos segundos dura el reel** (15, 30, 45, 60, 90 u otra duración de 3 a 90), al crearlo y en «Idea y guion». Antes siempre se creaba con 15 s.
- **Estudio de video: modo nuevo «Primero tu voz».** Tu voz se genera entera y HeyGen mueve los labios del clip para seguirla. Usa los créditos de tu plan de HeyGen, que se ven antes de aprobar. Con el gateway 0.1.11, ya incluido.

## 0.1.12 (2026-12-28)

- **Gateway 0.1.9.** Adjuntar en el chat una imagen o un archivo de hasta 10 MB ya no corta la conexión (antes fallaba a partir de unos 750 KB).
- **Hive Agents:** queda un solo modelo de chat, Qwen4 35B, que también lee imágenes y tiene 500.000 de contexto.
- **Los turnos ya no se cortan** si el modelo pide una herramienta que no tiene o si un especialista usa la calculadora.
- **NVIDIA:** se reintenta el error 502 y se retiran de la lista los modelos que ya no existen.

## 0.1.11 (2026-12-28)

- **Bee trabaja solo y pide relevo si se atasca.** Descubre las herramientas que necesita en cada turno y, si se atasca, un especialista con sus propias herramientas toma el relevo sabiendo lo ya hecho. También puedes pedirlo tú: «pásaselo a un especialista».
- **Tus conversaciones ya no parecen perdidas al arrancar.** Si el servicio tarda, la app lo dice, espera hasta 5 minutos y ofrece reintentar.
- **Las conversaciones siguen** después de cambiar el modelo o los ajustes, o de un rechazo del proveedor.
- **Pestaña Navegador:** Hive navega en tu Brave, Chrome, Chromium o Edge, en una ventana visible, con vista en vivo y «Parar».
- **Control del equipo:** elige el monitor, y toma o devuelve el control cuando quieras; Hive se pausa solo si usas el ratón o el teclado.

## 0.0.10 (2026-12-16)

- **Linux:** el AppImage ya no depende de una descarga en caliente sin fijar: el runtime se baja de una versión concreta, con reintentos y verificación SHA-256, y un fallo puntual de GitHub (504) ya no rompe la compilación.

## 0.0.9 (2026-12-16)

- **Publicación del release:** corregido el último paso del workflow, que borraba los instaladores descargados antes de subirlos a GitHub y hacía fallar la creación del release.

## 0.0.8 (2026-12-16)

- **Windows:** corregido el instalador `.msi`: WiX rechazaba los componentes por no tener un identificador fijo.
- **macOS:** corregida la creación del `.dmg`, que fallaba con «No space left on device» aunque había disco libre; ahora se fija su tamaño y se reintenta si el sistema lo deja ocupado.

## 0.0.7 (2026-12-16)

### Voz e imágenes por canal

- **Voz por canal.** En Canales, cada canal (Telegram, Discord, Slack, WhatsApp y el chat de la app) elige su modelo de transcripción, su modelo y su voz de respuesta, el modelo de lectura de imágenes, el de creación de imágenes y cuándo contesta con audio (solo si le hablan por voz, siempre o nunca). Solo se ofrecen proveedores activos; sin elegir se usa el modelo predeterminado del sistema.
- **Voces de cada proveedor.** HiveAgents (con idioma, acento y género, p. ej. «Lucía · Español de España · mujer»), ElevenLabs (las de tu cuenta, incluidas las clonadas), Gemini, Groq, OpenAI y la voz local Kitten. Al cambiar el modelo de voz del canal se suelta la voz elegida para el anterior.
- **Chat de la app con voz.** Botón de micrófono: graba, transcribe y envía el mensaje, que queda con su transcripción y un botón «Escuchar» para volver a oír la grabación. Si el mensaje fue por voz, la respuesta también se dice en voz alta y queda con su botón «Escuchar». Si la conversación no puede continuar (un turno falló), el mensaje se envía en una conversación nueva.
- **Audio limpio.** Lo que se dice no incluye formato Markdown, tablas, enlaces, código, emojis ni símbolos.
- **Audio que se reproduce.** Las respuestas de voz llegan a Telegram, WhatsApp, Discord y Slack en MP3, que todos reproducen.

### Ajustes

- **Verificar clave.** El botón «Verificar» de Proveedores muestra el loader y el resultado (válida o el motivo) junto a la tarjeta del proveedor, y reconoce la respuesta del gateway; antes parecía no hacer nada.
- **Cabecera.** La cabecera ya no repite los botones de minimizar, maximizar y cerrar de la ventana: son los de la barra de título del sistema.

### Instaladores

- **Un archivo por sistema:** Linux `.AppImage` (x64 y arm64), macOS `.dmg` (Intel y Apple Silicon) y Windows `.exe`, `.msi` y `Hive.Agents_x64.msix` (este último sin firmar, a la espera de la Store o de un certificado). Ya no se publican `.deb`, `.tar.gz` ni `.zip`.
- **Gateway con WhatsApp por QR.** El instalador comprueba que el gateway que lleva incluye la vinculación por QR y falla si no.
- **Windows:** corregido el error de compilación del candado de «una sola app» (usaba funciones solo de Unix). **macOS:** el `.dmg` ya no se queda sin espacio en el runner. **Linux:** corregido el permiso del script del AppImage.
- **Versiones.** `scripts/release.sh X.Y.Z` pone el número en `Cargo.toml`, `Cargo.lock`, el README y el CHANGELOG, y crea la etiqueta; el texto del release de GitHub sale de este CHANGELOG. No toca la versión del gateway (`GATEWAY_VERSION`).

## 0.0.6 (2026-12-16)

- **Proceso del agente en el chat.** Tras enviar un mensaje aparece el bloque «Pensando/Proceso» como en la app Tauri: razonamiento en vivo y cada acción que ejecuta el agente, con su estado.
- **Adjuntar archivos.** Botón «+» que abre el selector del sistema (`zenity`, `kdialog` o `yad` en Linux, `osascript` en macOS, PowerShell en Windows). El archivo se ve como chip con «Quitar», se puede enviar sin texto y se rechaza al instante si está vacío o pesa más de 10 MB.
- **Archivos devueltos por el agente.** Tarjeta con el nombre y botón para guardarlo en Descargas, sin pisar archivos existentes.
- **Edición 2024** de Rust (workspace y `hive-media`).
- Pendiente: probar visualmente; el selector requiere una herramienta de diálogo instalada en Linux.

