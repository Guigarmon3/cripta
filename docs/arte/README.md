# CRIPTA — conceptos de dirección de arte

Pixel art **auténtico** dibujado a la resolución interna del juego (480×270) y
exportado ×3 NEAREST a 1440×810. No son filtros sobre capturas: cada losa,
sprite, prop y pieza de HUD está dibujada píxel a píxel con un motor propio
(`qa/conceptos/pixelart.py`, fuera del repositorio). **No modifican el juego**:
son una propuesta para aprobar la dirección visual antes de tocar código ni
assets.

## Escenas

### Combate

![Sala de combate — pixel art](cripta-combate-pixel@3x.png)

### Menú de selección de clase

![Menú de selección de clase — pixel art](cripta-menu-pixel@3x.png)

### Sala del guardián

![Sala del guardián — pixel art](cripta-jefe-pixel@3x.png)

## Lámina de dirección

![Lámina de dirección de arte](cripta-direccion.png)

## Comparativas antes / después

Captura real del juego (antes) frente al concepto pixel art (después).

### Combate

![Comparativa de combate](comparativa-combate.png)

### Menú

![Comparativa de menú](comparativa-menu.png)

### Jefe

![Comparativa de jefe](comparativa-jefe.png)

## Dirección propuesta

- **Resolución:** 480×270 internos, ×3 NEAREST (1440×810). La UI se dibuja
  después de cuantizar para que el texto quede nítido.
- **Paleta:** 71 colores fijos: piedra azul-violeta, oro viejo, teal, violeta,
  sangre, hueso, acero, ascua, madera, musgo y piel. La luz se hace con
  tramado Bayer, no con colores nuevos.
- **Luz:** emisiva por props (portal teal, braseros de ascuas, ídolo, gemas),
  ambiente frío (0.62, 0.66, 0.90) y viñeta suave.
- **Materia:** losas de 32×32 con bisel, muro norte de ladrillo más oscuro que
  el suelo, musgo, grietas, runas y círculos rituales.
- **Sprites:** héroe 42 px, bruto 54 px, ídolo 60 px; contorno de 1 px, sombra
  en 3 tonos y rim light teal. Enemigos con barra propia; jefes con barra
  flotante.
- **Interfaz:** Silkscreen 8/16/24, paneles oscuros con filigrana dorada, botón
  DESCENDER y minimapa circular.
- **Escala:** objetos, props y criaturas más grandes y detallados que en la
  versión actual, con acabado indie de 2016.

## Notas

- La UI del juego actual usa Atkinson Hyperlegible; los conceptos usan
  Silkscreen (ya incluida en `assets/`).
- Los scripts que generan estas imágenes viven en `qa/conceptos/`, que está
  ignorado por git; aquí solo se publica el resultado para revisarlo.
- Los mockups anteriores, basados en filtros sobre capturas, se descartaron.

## Estado

Propuesta **pendiente de aprobación** (2026-12-14). El juego aún no se ha
modificado.
