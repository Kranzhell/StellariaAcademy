import { HttpErrorResponse } from '@angular/common/http';
import { Component, inject, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { MatButtonModule } from '@angular/material/button';
import { MatCardModule } from '@angular/material/card';
import { MatFormFieldModule } from '@angular/material/form-field';
import { MatInputModule } from '@angular/material/input';
import { MatProgressSpinnerModule } from '@angular/material/progress-spinner';

import { AppError } from '@core/errors/app-error';
import { SessionService } from '@core/session/session.service';
import { IdentityService } from '../identity.service';

@Component({
  selector: 'stl-identity-login',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    MatButtonModule,
    MatCardModule,
    MatFormFieldModule,
    MatInputModule,
    MatProgressSpinnerModule,
  ],
  templateUrl: './login.component.html',
  styleUrl: './login.component.scss',
})
export class LoginComponent {
  private readonly fb = inject(FormBuilder);
  private readonly identity = inject(IdentityService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);

  readonly loading = signal(false);
  readonly errorMessage = signal<string | null>(null);

  readonly form = this.fb.nonNullable.group({
    email: ['', [Validators.required, Validators.email]],
    password: ['', [Validators.required]],
  });

  constructor() {
    if (this.session.isLoggedIn()) {
      void this.router.navigate([this.returnUrl()]);
    }
  }

  onSubmit(): void {
    if (this.form.invalid || this.loading()) {
      this.form.markAllAsTouched();
      return;
    }

    this.loading.set(true);
    this.errorMessage.set(null);

    this.identity.login(this.form.getRawValue()).subscribe({
      next: (response) => {
        this.session.start(response);
        void this.router.navigateByUrl(this.returnUrl());
      },
      error: (err: HttpErrorResponse & AppError) => {
        this.loading.set(false);
        this.errorMessage.set(this.translateError(err));
      },
    });
  }

  private returnUrl(): string {
    return this.route.snapshot.queryParamMap.get('returnUrl') ?? '/identity';
  }

  private translateError(err: AppError): string {
    if (err.error === 'invalid_credentials') {
      return 'Correo o contraseña incorrectos.';
    }
    return err.message ?? 'No se pudo iniciar sesión.';
  }
}
