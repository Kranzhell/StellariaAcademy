import { Component, DestroyRef, Input, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { DirectoryService } from '@features/directory/directory.service';
import { GuardianResponse } from '@features/directory/directory.types';

@Component({
  selector: 'stl-guardian-detail',
  imports: [RouterLink],
  templateUrl: './guardian-detail.component.html',
  styleUrl: './guardian-detail.component.scss',
})
export class GuardianDetailComponent {
  @Input() id = '';

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly guardian = signal<GuardianResponse | null>(null);
  protected readonly loading = signal(false);

  protected readonly fullName = computed(() => {
    const g = this.guardian();
    return g ? `${g.person.first_names} ${g.person.last_names}` : '';
  });

  constructor() {
    if (this.id) {
      this.load(this.id);
    }
  }

  ngOnChanges(): void {
    if (this.id && this.guardian()?.id !== this.id) {
      this.load(this.id);
    }
  }

  private load(id: string): void {
    this.loading.set(true);
    this.directory
      .getGuardian(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (g) => {
          this.guardian.set(g);
          this.loading.set(false);
        },
        error: () => {
          this.loading.set(false);
        },
      });
  }
}