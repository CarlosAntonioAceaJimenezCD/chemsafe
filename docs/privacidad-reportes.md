# Privacidad de los reportes automáticos de error

El envío automático de reportes es **opcional** y está desactivado por defecto. Es independiente del antiguo «Enviar automáticamente feedback y reportes de errores», que abre el correo del usuario.

## Qué se envía

`POST` JSON a un endpoint HTTPS configurado por el usuario:

```json
{
  "esquema": 1,
  "fuente": "chemsafe",
  "reportes": [{
    "ts": 1760000000,
    "plataforma": "web",
    "version": "0.1.0",
    "continente": "Europa",
    "idioma": "es",
    "modulo": "pug",
    "tipo": "red",
    "mensaje": "Error de red",
    "veces": 1,
    "intentos": 0,
    "ultimo_intento": 0
  }]
}
```

- `continente` es una preferencia de la interfaz, no geolocalización.
- `mensaje` pasa por una lista blanca de mensajes canónicos; el texto original del error (que puede contener URLs, rutas o identificadores) **nunca se envía**.

## Qué NO se envía

Búsquedas, nombres de sustancias, CAS/CID/fórmulas, rutas de archivos, nombre de usuario, correo configurado, claves de DeepL/CAS, `userAgent`, zona horaria, IP reportada por la app, cookies ni identificadores de dispositivo.

El servidor del endpoint **sí ve la dirección IP** de la conexión: es dato personal para su operador. Este documento no sustituye la política de privacidad del endpoint.

## Cola, reintentos y retirada

- Máximo **50** reportes; dedupe por módulo/tipo/mensaje/versión/plataforma en una ventana de 24 h.
- Reintentos con backoff 5, 10, 20, 40 y 80 minutos.
- Si el envío falla, el reporte se conserva en la cola; el fallo del envío **no genera** otro reporte.
- Al desactivar la opción se borra la cola local y se anula el registro de consentimiento.

## CSP en la web pública

GitHub Pages solo permite una meta CSP inyectada en la compilación. Un dominio arbitrario escrito por el usuario será bloqueado por `connect-src`; el estado de la interfaz lo indicará. El mantenedor puede permitir un origen propio con la variable `FEEDBACK_ORIGIN` del repositorio. En las apps nativas el cliente HTTP corre en Rust y no está sujeto a esa CSP.

## Responsable y retención

El responsable del tratamiento es quien opera el endpoint configurado. Se recomienda retención de 30–90 días, acceso restringido, sin compartir con terceros y procedimiento de borrado por fecha/IP. Esta guía es orientación, no consejo legal.
