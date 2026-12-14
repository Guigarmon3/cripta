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

### Post-proceso (con y sin efecto)

Arriba, la captura sin post-proceso; abajo, el juego con bloom, grading y grano
sobre la misma escena y semilla.

![Comparativa de post-proceso](comparativa-postproceso.png)

Detalles al 200 %: [círculo ritual](detalle-postproceso-ritual.png) ·
[estatua y brasero](detalle-postproceso-estatua.png).

### Escenario: suelo limpio y props con contorno

Capturas reales de la misma escena y semilla. A la izquierda, el estado
publicado en `0ac0fa7`; a la derecha, la pasada de escenario del 2026-12-14.

![Comparativa de escenario](comparativa-escenario.png)

- Se retiraron las runas doradas sueltas del suelo: a 480×270 se leían como
  objetos recogibles y competían con las monedas y los orbes.
- Las grietas se reducen (`n2 > 0.90`) y el bisel de cada losa gana contraste
  (`hi` 0.72, `lo` 0.95) para que la rejilla de 32×32 se lea sin ruido.
- Barriles, cajas, urnas y estatuas llevan una silueta de tinta de 1 px detrás,
  el mismo recurso de los sprites, para que no se fundan con el suelo.

## Dirección aplicada

- **Resolución:** 480×270 internos, ×3 NEAREST (1440×810). La UI se dibuja
  después de cuantizar para que el texto quede nítido.
- **Paleta:** 71 colores fijos: piedra azul-violeta, oro viejo, teal, violeta,
  sangre, hueso, acero, ascua, madera, musgo y piel. La luz se hace con
  tramado y velos de color, no con colores nuevos.
- **Luz:** emisiva por props (portal teal, braseros de ascuas, ídolo, gemas),
  ambiente frío (0.62, 0.66, 0.90) y viñeta suave.
- **Materia:** losas de 32×32 con bisel, muro norte de ladrillo más oscuro que
  el suelo, musgo, grietas contenidas y círculos rituales. Las runas doradas
  sueltas se retiraron porque parecían objetos recogibles. Las salas grandes y
  gigantes ganan altura de muro para que el santuario y los estandartes tengan
  sitio. En el juego se añaden braseros, antorchas, medallones, estandartes con
  llave, estanterías de pociones, columnas con basa y capitel, y huesos.
- **Santuario:** arco de medio punto con marco de piedra, filo dorado, relleno
  teal tramado, chispas, alféizar ancho y velas, apoyado en el suelo de la
  sala como el portal del concepto.
- **Braseros:** pie de hierro, cuenco de bronce oscuro con brasas y una llama
  ancha de tres capas que proyecta un charco de luz cálido amplio (sin halos
  circulares alrededor del cuenco).
- **Enemigos:** el color del elemento se hunde hacia la tinta para que las
  túnicas ganen peso; el acento luminoso conserva la saturación. Los sprites
  de héroes, enemigos y guardianes se mantienen sin cambios en esta pasada.
- **Props:** barriles, cajas, urnas y estatuas se dibujan con contorno de tinta
  de 1 px y volumen de dos tonos, como el resto de los sprites.
- **Capturas QA:** `CRIPTA_SEED` fija la semilla del mundo solo en las
  capturas; la escena `combat` usa la semilla 1 y una sala Grande con puertas
  este/oeste para comparar siempre el mismo encuadre.
- **Sprites:** los conceptos dibujan al héroe a 42 px, al bruto a 54 px y al
  ídolo a 60 px. El juego conserva sus propios sprites pixel art (`pixel.rs`)
  y añade la decoración procedural de `art.rs` con la misma paleta.
- **Interfaz:** Silkscreen en toda la UI con filtro Nearest, paneles oscuros
  con filigrana dorada, botón DESCENDER cálido, minimapa circular y barra de
  jefe con placa oscura y vida segmentada.
- **HUD:** cabecera negra con escuadras doradas, piso, nivel, sala y XP fina;
  barra inferior con cristal teal, vida segmentada, esquiva, seis ranuras
  enmarcadas, llaves y oro.
- **Post-proceso:** el blit de 480×270 a la ventana añade bloom de 14 muestras
  (espiral áurea), grading suave (contraste 1,07, saturación 1,10, sombras
  violeta y luces ámbar) y grano anclado a la rejilla lógica a 12 fps. La UI
  queda fuera del efecto porque se pinta después, en resolución nativa.
- **Ambiente:** 48 motas de polvo dorado y brasas deterministas con paralaje y
  parpadeo, dibujadas antes del fundido de sala. No tocan la simulación.
- **Coste:** 0,70 ms por fotograma frente a 0,64 ms sin post a 1920×1080
  (`CRIPTA_BENCH`), unas 1400 fps. Ajustable con `CRIPTA_POST`, `CRIPTA_BLOOM`,
  `CRIPTA_GLOW` y `CRIPTA_GRAIN`.

## Notas

- El juego usa Silkscreen en toda la UI (incluida en `assets/`); Atkinson
  Hyperlegible sigue en `assets/` pero ya no se incrusta en el binario.
- Los scripts que generan estas imágenes viven en `qa/conceptos/`, que está
  ignorado por git; aquí solo se publica el resultado para revisarlo.
- Los mockups anteriores, basados en filtros sobre capturas, se descartaron.

## Estado

Dirección **aplicada al juego** (2026-12-14). Los conceptos se conservan como
referencia de arte. Ese mismo día se limpió el suelo (fuera runas sueltas,
menos grietas y bisel más marcado) y se dio contorno de tinta a los props;
los sprites de personajes no se tocaron.
