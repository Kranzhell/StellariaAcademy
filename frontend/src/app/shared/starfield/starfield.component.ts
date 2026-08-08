import { Component, Input } from '@angular/core';

// =============================================================================
// StarfieldComponent
// =============================================================================
// Fondo decorativo de estrellas distribuidas pseudoaleatoriamente con
// animacion twinkle. Pensado como segunda capa detras del contenido
// de login y setup (la primera capa es bg-(--color-surface-sunken)).
//
// Cada estrella tiene un delay de animacion random para que el
// parpadeo no sea sincronizado. Las estrellas no son navegables ni
// focuseables: aria-hidden via role="presentation" en el contenedor.
//
// Sin librerias. SVG inline generado a mano, distribucion en
// grilla con jitter (posiciones calculadas en build-time).
// =============================================================================

@Component({
  selector: 'stl-starfield',
  imports: [],
  templateUrl: './starfield.component.html',
  styleUrl: './starfield.component.scss',
})
export class StarfieldComponent {
  @Input() count = 40;
  @Input() seed = 0;
  @Input() opacityMin = 0.2;
  @Input() opacityMax = 0.5;

  protected get stars(): { cx: number; cy: number; r: number; delay: number; duration: number }[] {
    return generateStars(this.count, this.seed, this.opacityMin, this.opacityMax);
  }
}

function generateStars(
  count: number,
  seed: number,
  opacityMin: number,
  opacityMax: number,
): { cx: number; cy: number; r: number; delay: number; duration: number }[] {
  const out: { cx: number; cy: number; r: number; delay: number; duration: number }[] = [];
  const rng = mulberry32(seed === 0 ? 0xC0FFEE : seed);
  for (let i = 0; i < count; i++) {
    const gridX = (i % 10) * 10 + rng() * 9;
    const gridY = Math.floor(i / 10) * 10 + rng() * 9;
    out.push({
      cx: gridX + rng() * 2,
      cy: gridY + rng() * 2,
      r: rng() > 0.8 ? 1.6 : 1,
      delay: rng() * 4,
      duration: 4 + rng() * 4,
    });
  }
  return out;
}

function mulberry32(a: number): () => number {
  return function () {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}