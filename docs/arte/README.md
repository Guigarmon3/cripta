# CRIPTA — conceptos de dirección de arte

Pixel art **auténtico** dibujado a la resolución interna del juego (480×270) y
exportado ×3 NEAREST a 1440×810. No son filtros sobre capturas: cada losa,
sprite, prop y pieza de HUD está dibujada píxel a píxel con un motor propio
(`qa/conceptos/pixelart.py`, fuera del repositorio). Estos conceptos aprobaron
la dirección visual y ya están **aplicados al juego**: el terreno y la
decoración viven en `src/art.rs`, y el HUD, el minimapa y los menús siguen
estas piezas.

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

## Dirección aplicada

- **Resolución:** 480×270 internos, ×3 NEAREST (1440×810). La UI se dibuja
  después de cuantizar para que el texto quede nítido.
- **Paleta:** 71 colores fijos: piedra azul-violeta, oro viejo, teal, violeta,
  sangre, hueso, acero, ascua, madera, musgo y piel. La luz se hace con
  tramado y velos de color, no con colores nuevos.
- **Luz:** emisiva por props (portal teal, braseros de ascuas, ídolo, gemas),
  ambiente frío (0.62, 0.66, 0.90) y viñeta suave.
- **Materia:** losas de 32×32 con bisel, muro norte de ladrillo más oscuro que
  el suelo, musgo, grietas, runas y círculos rituales. En el juego se añaden
  braseros, antorchas, medallones, estandartes con llave, estanterías de
  pociones y huesos.
- **Sprites:** los conceptos dibujan al héroe a 42 px, al bruto a 54 px y al
  ídolo a 60 px. El juego conserva sus propios sprites pixel art (`pixel.rs`)
  y añade la decoración procedural de `art.rs` con la misma paleta.
- **Interfaz:** Silkscreen en toda la UI con filtro Nearest, paneles oscuros
  con filigrana dorada, botón DESCENDER cálido, minimapa circular y barra de
  jefe con placa oscura y vida segmentada.
- **HUD:** cabecera negra con escuadras doradas, piso, nivel, sala y XP fina;
  barra inferior con cristal teal, vida segmentada, esquiva, seis ranuras
  enmarcadas, llaves y oro.

## Notas

- El juego usa Silkscreen en toda la UI (incluida en `assets/`); Atkinson
  Hyperlegible sigue en `assets/` pero ya no se incrusta en el binario.
- Los scripts que generan estas imágenes viven en `qa/conceptos/`, que está
  ignorado por git; aquí solo se publica el resultado para revisarlo.
- Los mockups anteriores, basados en filtros sobre capturas, se descartaron.

## Estado

Dirección **aplicada al juego** (2026-12-14). Los conceptos se conservan como
referencia de arte.
