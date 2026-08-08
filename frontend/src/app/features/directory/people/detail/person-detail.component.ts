import { Component, DestroyRef, Input, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { DirectoryService } from '@features/directory/directory.service';
import { PersonResponse } from '@features/directory/directory.types';

// =============================================================================
// PersonDetailComponent
// =============================================================================
// Vista de lectura de una persona. Resuelve la `id` recibida por
// `withComponentInputBinding` y muestra los campos disponibles. `email`
// siempre llega null del backend (people.email es citext y la entidad
// esta marcada #[sea_orm(ignore)]); se muestra como "no disponible" en
// lugar de inventar valor.
// =============================================================================

@Component({
  selector: 'stl-person-detail',
  imports: [RouterLink],
  templateUrl: './person-detail.component.html',
  styleUrl: './person-detail.component.scss',
})
export class PersonDetailComponent {
  @Input() id = '';

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly person = signal<PersonResponse | null>(null);
  protected readonly loading = signal(false);

  protected readonly fullName = computed(() => {
    const p = this.person();
    return p ? `${p.first_names} ${p.last_names}` : '';
  });

  protected readonly documentLabel = computed(() => {
    const p = this.person();
    if (!p || !p.document_type || !p.document_number) {
      return null;
    }
    return `${p.document_type}-${p.document_number}`;
  });

  protected readonly birthDateLabel = computed(() => {
    const bd = this.person()?.birth_date;
    if (!bd) {
      return null;
    }
    return new Intl.DateTimeFormat('es-VE', {
      day: '2-digit',
      month: 'long',
      year: 'numeric',
    }).format(new Date(bd));
  });

  constructor() {
    if (this.id) {
      this.load(this.id);
    }
  }

  ngOnChanges(): void {
    if (this.id && this.person()?.id !== this.id) {
      this.load(this.id);
    }
  }

  private load(id: string): void {
    this.loading.set(true);
    this.directory
      .getPerson(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (p) => {
          this.person.set(p);
          this.loading.set(false);
        },
        error: () => {
          this.loading.set(false);
        },
      });
  }
}