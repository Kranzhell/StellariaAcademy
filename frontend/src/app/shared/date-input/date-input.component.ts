/* Hallmark · component: date-input · genre: editorial · theme: Stellaria
 * states: default · hover · focus · active · disabled · loading · error · success
 * contrast: pass (46–50)
 * Field Sheet · drill-down days → months → years con selector de mes y año
 * Popover anclado al input via Angular CDK Overlay (FlexibleConnectedPositionStrategy):
 * - Flip abajo → arriba cuando no hay espacio debajo
 * - withPush(true): ajuste al viewport si cabe en una sola dirección
 * - scrollStrategies.reposition(): sigue al input cuando el contenedor hace scroll
 * El pane se monta en .cdk-overlay-container, reparentado por OverlayHostService
 * dentro del <stl-form-dialog> / <stl-confirm-dialog> activo.
 */
import {
  Component,
  DestroyRef,
  ElementRef,
  HostListener,
  Input,
  TemplateRef,
  ViewChild,
  ViewContainerRef,
  computed,
  forwardRef,
  inject,
  signal,
} from '@angular/core';
import { ControlValueAccessor, FormsModule, NG_VALUE_ACCESSOR } from '@angular/forms';
import {
  Overlay,
  OverlayRef,
  ConnectedPosition,
} from '@angular/cdk/overlay';
import { TemplatePortal } from '@angular/cdk/portal';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { parseLocalDate } from '@core/utils/local-date';
import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// DateInputComponent
// =============================================================================
// Input de fecha con calendario popover custom (sin depender del date picker
// nativo del navegador, que tiene UX inconsistente entre SO y es feo en
// desktop). El valor expuesto al FormControl es ISO 8601 (YYYY-MM-DD),
// identico al contrato del backend; el usuario ve y edita DD/MM/AAAA.
//
// El popover se monta via Angular CDK Overlay anclado al input:
//   - Preferred position: abajo, alineado al inicio del input
//   - Flip: arriba cuando no hay espacio debajo (FlexibleConnectedPositionStrategy)
//   - Push: conPush(true) → empuja al viewport si cabe en una sola dirección
//   - scrollStrategies.reposition() → sigue al input al scrollear el body del dialog
//
// Drill-down de 3 niveles:
//   days → (click title) → months → (click title) → years
// En cada nivel el header expone chevrons para navegar:
//   days:   [<<prev-year] [<prev-month] [title] [>next-month] [>>next-year]
//   months: [<prev-year] [title=year] [>next-year]
//   years:  [<prev-decade] [title=decade-range] [>next-decade]
//
// API consistente con <stl-text-input>: label, helperText, required,
// invalid, touched. Estados default/hover/focus/active/disabled/error
// cubiertos. Sin inyeccion de NgControl (mismo patron que los otros
// shared dumb).
//
// Keyboard:
//   - En days grid: ←→↑↓ navegan dias; PageUp/PageDown cambia mes;
//     Shift+PageUp/PageDown cambia ano; Enter selecciona; Esc cierra.
//   - En months grid: ←→ navegan meses; ↑↓ saltan 3 meses (fila);
//     Enter selecciona (vuelve a days); Esc cierra.
//   - En years grid: ←→ navegan anos; ↑↓ saltan 3 anos; Enter
//     selecciona (vuelve a months); Esc cierra.
// =============================================================================

const WEEK_DAY_LABELS = ['L', 'M', 'X', 'J', 'V', 'S', 'D'] as const;
const MONTH_LABELS = [
  'Enero', 'Febrero', 'Marzo', 'Abril', 'Mayo', 'Junio',
  'Julio', 'Agosto', 'Septiembre', 'Octubre', 'Noviembre', 'Diciembre',
] as const;
const MONTH_LABELS_SHORT = [
  'Ene', 'Feb', 'Mar', 'Abr', 'May', 'Jun',
  'Jul', 'Ago', 'Sep', 'Oct', 'Nov', 'Dic',
] as const;

const ISO_RE = /^(\d{4})-(\d{2})-(\d{2})$/;
const LOCAL_RE = /^(\d{2})\/(\d{2})\/(\d{4})$/;

type ViewMode = 'days' | 'months' | 'years';

const POPOVER_POSITIONS: ConnectedPosition[] = [
  { originX: 'start', originY: 'bottom', overlayX: 'start', overlayY: 'top',    weight: 3 },
  { originX: 'start', originY: 'top',    overlayX: 'start', overlayY: 'bottom', weight: 2 },
  { originX: 'end',   originY: 'bottom', overlayX: 'end',   overlayY: 'top',    weight: 1 },
  { originX: 'end',   originY: 'top',    overlayX: 'end',   overlayY: 'bottom', weight: 0 },
];

@Component({
  selector: 'stl-date-input',
  imports: [FormsModule, IconComponent],
  templateUrl: './date-input.component.html',
  styleUrl: './date-input.component.scss',
  providers: [
    {
      provide: NG_VALUE_ACCESSOR,
      useExisting: forwardRef(() => DateInputComponent),
      multi: true,
    },
  ],
})
export class DateInputComponent implements ControlValueAccessor {
  @Input() inputId = '';
  @Input() label = '';
  @Input() helperText = '';
  @Input() placeholder = 'DD/MM/AAAA';
  @Input() required = false;
  @Input() invalid = false;
  @Input() touched = false;
  @Input() min: string | null = null;
  @Input() max: string | null = null;
  /** Oculta el botón «Borrar fecha» en fechas obligatorias. */
  @Input() clearable = true;

  private readonly host = inject(ElementRef<HTMLElement>);
  private readonly viewContainerRef = inject(ViewContainerRef);
  private readonly overlay = inject(Overlay);
  private readonly destroyRef = inject(DestroyRef);

  @ViewChild('picker', { static: true })
  private pickerTemplate!: TemplateRef<unknown>;

  protected readonly weekDayLabels = WEEK_DAY_LABELS;
  protected readonly monthLabels = MONTH_LABELS;
  protected readonly monthLabelsShort = MONTH_LABELS_SHORT;
  protected readonly helperId = computed(() => `${this.inputId || 'stl'}-helper`);

  /** Método (no computed): `invalid`/`touched` son inputs planos. */
  protected showError(): boolean {
    return this.invalid && this.touched;
  }

  protected showClear(): boolean {
    return this.clearable && !!this.displayValue() && !this.disabled();
  }

  /** ISO YYYY-MM-DD. Vacio cuando no hay valor. */
  private readonly _isoValue = signal<string>('');
  protected readonly isoValue = this._isoValue.asReadonly();

  /** Display DD/MM/AAAA. Se renderiza en el input visible. */
  protected readonly displayValue = signal<string>('');

  /** Estado del popover. */
  protected readonly open = signal(false);
  protected readonly viewYear = signal<number>(new Date().getFullYear());
  protected readonly viewMonth = signal<number>(new Date().getMonth() + 1);
  protected readonly focusedDate = signal<Date>(new Date());
  protected readonly typedError = signal<string | null>(null);

  /** Drill-down. */
  protected readonly view = signal<ViewMode>('days');
  protected readonly focusedMonthInView = signal<number>(new Date().getMonth() + 1);
  protected readonly focusedYearInView = signal<number>(new Date().getFullYear());

  protected readonly disabled = signal(false);

  /** Overlay CDK. Lazy: se crea en la primera apertura y se reusa. */
  private overlayRef: OverlayRef | null = null;
  private outsidePointerSub: { unsubscribe(): void } | null = null;

  @ViewChild('trigger', { static: true })
  private triggerRef!: ElementRef<HTMLInputElement>;

  // ── Helpers ──────────────────────────────────────────────────────

  protected readonly monthLabel = computed(() => {
    const m = this.viewMonth();
    return MONTH_LABELS[m - 1] ?? '';
  });

  protected readonly headerTitle = computed(() => {
    switch (this.view()) {
      case 'days':   return `${this.monthLabel()} ${this.viewYear()}`;
      case 'months': return `${this.viewYear()}`;
      case 'years': {
        const start = Math.floor(this.viewYear() / 10) * 10;
        return `${start} - ${start + 9}`;
      }
    }
  });

  protected readonly headerTitleClickable = computed(() => this.view() !== 'years');

  /** 42 cells = 6 weeks × 7 days. */
  protected readonly calendarDays = computed(() => {
    const year = this.viewYear();
    const month = this.viewMonth();
    const first = new Date(year, month - 1, 1);
    const mondayOffset = (first.getDay() + 6) % 7;
    const start = new Date(year, month - 1, 1 - mondayOffset);
    const cells: Array<{
      readonly date: Date;
      readonly iso: string;
      readonly inMonth: boolean;
      readonly isToday: boolean;
      readonly isSelected: boolean;
      readonly isFocused: boolean;
      readonly disabled: boolean;
    }> = [];
    const today = new Date();
    const selectedIso = this._isoValue();
    const focusedIso = toIso(this.focusedDate());
    const minIso = this.min;
    const maxIso = this.max;
    for (let i = 0; i < 42; i++) {
      const d = new Date(start.getFullYear(), start.getMonth(), start.getDate() + i);
      const iso = toIso(d);
      cells.push({
        date: d,
        iso,
        inMonth: d.getMonth() + 1 === month,
        isToday: toIso(d) === toIso(today),
        isSelected: iso === selectedIso,
        isFocused: iso === focusedIso,
        disabled:
          (minIso !== null && iso < minIso) ||
          (maxIso !== null && iso > maxIso),
      });
    }
    return cells;
  });

  /** 12 meses del año en viewYear. */
  protected readonly monthGrid = computed(() => {
    const year = this.viewYear();
    const todayYear = new Date().getFullYear();
    const todayMonth = new Date().getMonth() + 1;
    const minIso = this.min;
    const maxIso = this.max;
    const currentMonth = this.viewMonth();
    return Array.from({ length: 12 }, (_, i) => {
      const month = i + 1;
      return {
        month,
        label: MONTH_LABELS_SHORT[i]!,
        isCurrent: year === todayYear && month === todayMonth,
        isSelected: year === this.focusedYearInView() && month === this.focusedMonthInView(),
        isFocused: month === this.focusedMonthInView(),
        disabled: !monthIsInRange(year, month, minIso, maxIso),
      };
    });
  });

  /** 12 años centrados en la década (estilo Material: padding ±1). */
  protected readonly yearGrid = computed(() => {
    const decadeStart = Math.floor(this.viewYear() / 10) * 10;
    const todayYear = new Date().getFullYear();
    const minIso = this.min;
    const maxIso = this.max;
    const focusedYear = this.focusedYearInView();
    return Array.from({ length: 12 }, (_, i) => {
      const year = decadeStart - 1 + i;
      const inRange = yearIsInRange(year, minIso, maxIso);
      return {
        year,
        isCurrent: year === todayYear,
        isSelected: year === focusedYear,
        isFocused: year === focusedYear,
        isDecadeEdge: year < decadeStart || year > decadeStart + 9,
        disabled: !inRange,
      };
    });
  });

  protected helperTextDisplay(): string {
    if (this.showError()) {
      return this.typedError() ?? this.helperText ?? 'Fecha no válida.';
    }
    return this.typedError() ?? this.helperText;
  }

  protected helperToneClass(): string {
    if (this.showError() || this.typedError() !== null) {
      return 'text-(--stl-danger)';
    }
    return 'text-(--stl-ink-muted)';
  }

  // ── CVA ───────────────────────────────────────────────────────────

  private onChange: (value: string) => void = () => {};
  private onTouched: () => void = () => {};

  writeValue(value: string): void {
    const iso = value ?? '';
    this.typedError.set(null);
    this._isoValue.set(iso);
    this.displayValue.set(formatIsoToLocal(iso));
  }

  registerOnChange(fn: (value: string) => void): void {
    this.onChange = fn;
  }

  registerOnTouched(fn: () => void): void {
    this.onTouched = fn;
  }

  setDisabledState(isDisabled: boolean): void {
    this.disabled.set(isDisabled);
  }

  // ── Input manual ──────────────────────────────────────────────────

  protected onInputChange(value: string): void {
    const caret = this.triggerRef.nativeElement.selectionStart ?? value.length;
    const masked = maskLocalDate(value);
    if (masked !== value) {
      this.displayValue.set(masked);
      const el = this.triggerRef.nativeElement;
      el.value = masked;
      const pos = caretIndexAfterDigits(masked, value.slice(0, caret).replace(/\D/g, '').length);
      el.setSelectionRange(pos, pos);
    }
    const trimmed = masked.trim();
    if (trimmed === '') {
      this.typedError.set(null);
      this.displayValue.set('');
      this._isoValue.set('');
      this.onChange('');
      return;
    }
    const match = trimmed.match(LOCAL_RE);
    if (!match) {
      this.rejectTyped('Usa el formato DD/MM/AAAA.', masked);
      return;
    }
    const day = Number(match[1]);
    const month = Number(match[2]);
    const year = Number(match[3]);
    const candidate = new Date(year, month - 1, day);
    if (
      candidate.getFullYear() !== year ||
      candidate.getMonth() !== month - 1 ||
      candidate.getDate() !== day
    ) {
      this.rejectTyped('La fecha no existe.', masked);
      return;
    }
    const iso = toIso(candidate);
    if ((this.min !== null && iso < this.min) || (this.max !== null && iso > this.max)) {
      this.rejectTyped('La fecha está fuera del rango permitido.', masked);
      return;
    }
    this.typedError.set(null);
    this.displayValue.set(trimmed);
    this._isoValue.set(iso);
    this.focusedDate.set(candidate);
    this.viewYear.set(year);
    this.viewMonth.set(month);
    this.focusedMonthInView.set(month);
    this.focusedYearInView.set(year);
    this.onChange(iso);
  }

  /** Texto inválido nunca deja el valor válido anterior en el control. */
  private rejectTyped(message: string, display: string): void {
    this.typedError.set(message);
    this.displayValue.set(display);
    this._isoValue.set('');
    this.onChange('');
  }

  protected onInputBlur(): void {
    this.onTouched();
  }

  /** Salto directo a un año dentro del rango `min`/`max`. */
  protected jumpToYear(raw: string): void {
    const year = Number(raw);
    if (!Number.isInteger(year) || !yearIsInRange(year, this.min, this.max)) return;
    this.viewYear.set(year);
    this.focusedYearInView.set(year);
  }

  /** Salto directo a un mes del año visible. */
  protected jumpToMonth(raw: string): void {
    const month = Number(raw);
    if (!Number.isInteger(month) || month < 1 || month > 12) return;
    if (!monthIsInRange(this.viewYear(), month, this.min, this.max)) return;
    this.selectMonth(month);
  }

  // ── Popover (CDK Overlay) ─────────────────────────────────────────

  protected togglePopover(): void {
    if (this.disabled()) return;
    if (this.open()) {
      this.closePopover();
    } else {
      this.openPopover();
    }
  }

  protected openPopover(): void {
    const iso = this._isoValue();
    if (iso) {
      const d = parseLocalDate(iso);
      this.viewYear.set(d.getFullYear());
      this.viewMonth.set(d.getMonth() + 1);
      this.focusedMonthInView.set(d.getMonth() + 1);
      this.focusedYearInView.set(d.getFullYear());
      this.focusedDate.set(d);
    } else {
      const today = new Date();
      this.viewYear.set(today.getFullYear());
      this.viewMonth.set(today.getMonth() + 1);
      this.focusedMonthInView.set(today.getMonth() + 1);
      this.focusedYearInView.set(today.getFullYear());
      this.focusedDate.set(today);
    }
    this.view.set('days');
    this.open.set(true);
    this.attachOverlay();
  }

  protected closePopover(): void {
    this.open.set(false);
    this.detachOverlay();
  }

  private ensureOverlay(): OverlayRef {
    if (this.overlayRef) return this.overlayRef;
    const trigger = this.triggerRef.nativeElement;
    const positionStrategy = this.overlay
      .position()
      .flexibleConnectedTo(trigger)
      .withFlexibleDimensions(false)
      .withPush(true)
      .withViewportMargin(8)
      .withPositions(POPOVER_POSITIONS);
    this.overlayRef = this.overlay.create({
      positionStrategy,
      scrollStrategy: this.overlay.scrollStrategies.reposition(),
      panelClass: 'stl-date-pane',
      hasBackdrop: false,
    });
    return this.overlayRef;
  }

  private attachOverlay(): void {
    const ref = this.ensureOverlay();
    if (ref.hasAttached()) return;
    const portal = new TemplatePortal(this.pickerTemplate, this.viewContainerRef);
    ref.attach(portal);
    this.outsidePointerSub?.unsubscribe();
    this.outsidePointerSub = ref
      .outsidePointerEvents()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((event) => {
        // El toggle button vive dentro del host pero fuera del pane; si el
        // click viene del propio botón o del input, lo maneja togglePopover().
        const target = event.target as Node | null;
        if (target && this.host.nativeElement.contains(target)) return;
        if (this.open()) this.closePopover();
      });
  }

  private detachOverlay(): void {
    this.overlayRef?.detach();
  }

  // ── Header navigation ────────────────────────────────────────────

  /** Interpretacion del chevron izquierdo segun vista. */
  protected goToPrev(): void {
    switch (this.view()) {
      case 'days':
        this.viewMonth.update((m) => (m === 1 ? 12 : m - 1));
        if (this.viewMonth() === 12) {
          this.viewYear.update((y) => y - 1);
        }
        break;
      case 'months':
        this.viewYear.update((y) => y - 1);
        break;
      case 'years':
        this.viewYear.update((y) => y - 10);
        break;
    }
  }

  /** Interpretacion del chevron derecho segun vista. */
  protected goToNext(): void {
    switch (this.view()) {
      case 'days':
        this.viewMonth.update((m) => (m === 12 ? 1 : m + 1));
        if (this.viewMonth() === 1) {
          this.viewYear.update((y) => y + 1);
        }
        break;
      case 'months':
        this.viewYear.update((y) => y + 1);
        break;
      case 'years':
        this.viewYear.update((y) => y + 10);
        break;
    }
  }

  /** Salto de +/-1 año explicito (botones en dias). */
  protected goToPrevYear(): void {
    this.viewYear.update((y) => y - 1);
  }

  protected goToNextYear(): void {
    this.viewYear.update((y) => y + 1);
  }

  // ── Drill-down / drill-up ────────────────────────────────────────

  /** Click en el titulo del header. Sube un nivel en la jerarquia. */
  protected onHeaderTitleClick(): void {
    if (!this.headerTitleClickable()) return;
    if (this.view() === 'days') {
      this.view.set('months');
      this.focusedMonthInView.set(this.viewMonth());
      this.focusedYearInView.set(this.viewYear());
    } else if (this.view() === 'months') {
      this.view.set('years');
      this.focusedYearInView.set(this.viewYear());
    }
  }

  protected selectMonth(month: number): void {
    if (!monthIsInRange(this.viewYear(), month, this.min, this.max)) return;
    this.viewMonth.set(month);
    this.focusedMonthInView.set(month);
    this.focusedDate.set(new Date(this.viewYear(), month - 1, 1));
    this.view.set('days');
  }

  protected selectYear(year: number): void {
    if (!yearIsInRange(year, this.min, this.max)) return;
    this.viewYear.set(year);
    this.focusedYearInView.set(year);
    this.view.set('months');
  }

  protected selectDay(day: { readonly date: Date; readonly iso: string; readonly disabled: boolean }): void {
    if (day.disabled) return;
    this._isoValue.set(day.iso);
    this.displayValue.set(formatIsoToLocal(day.iso));
    this.focusedDate.set(day.date);
    this.viewYear.set(day.date.getFullYear());
    this.viewMonth.set(day.date.getMonth() + 1);
    this.focusedMonthInView.set(day.date.getMonth() + 1);
    this.focusedYearInView.set(day.date.getFullYear());
    this.onChange(day.iso);
    this.open.set(false);
    this.detachOverlay();
  }

  protected selectToday(): void {
    const today = new Date();
    const iso = toIso(today);
    if ((this.min !== null && iso < this.min) || (this.max !== null && iso > this.max)) {
      return;
    }
    this._isoValue.set(iso);
    this.displayValue.set(formatIsoToLocal(iso));
    this.focusedDate.set(today);
    this.viewYear.set(today.getFullYear());
    this.viewMonth.set(today.getMonth() + 1);
    this.focusedMonthInView.set(today.getMonth() + 1);
    this.focusedYearInView.set(today.getFullYear());
    this.onChange(iso);
    this.open.set(false);
    this.detachOverlay();
  }

  protected clearValue(): void {
    this._isoValue.set('');
    this.displayValue.set('');
    this.typedError.set(null);
    this.onChange('');
  }

  // ── Keyboard navigation ──────────────────────────────────────────

  protected onDaysKeydown(event: KeyboardEvent, day: { readonly date: Date }): void {
    let next: Date | null = null;
    switch (event.key) {
      case 'ArrowLeft':  next = addDays(day.date, -1); break;
      case 'ArrowRight': next = addDays(day.date, 1); break;
      case 'ArrowUp':    next = addDays(day.date, -7); break;
      case 'ArrowDown':  next = addDays(day.date, 7); break;
      case 'PageUp':
        next = event.shiftKey ? addMonths(day.date, -12) : addMonths(day.date, -1);
        break;
      case 'PageDown':
        next = event.shiftKey ? addMonths(day.date, 12) : addMonths(day.date, 1);
        break;
      case 'Enter':
      case ' ':
        event.preventDefault();
        this.selectDay({ date: day.date, iso: toIso(day.date), disabled: false });
        return;
      case 'Escape':
        event.preventDefault();
        this.closePopover();
        return;
      default:
        return;
    }
    if (next) {
      event.preventDefault();
      this.focusDay(next);
    }
  }

  protected onMonthsKeydown(event: KeyboardEvent, month: number): void {
    let next: number | null = null;
    switch (event.key) {
      case 'ArrowLeft':  next = month === 1 ? 12 : month - 1; break;
      case 'ArrowRight': next = month === 12 ? 1 : month + 1; break;
      case 'ArrowUp':    next = month <= 3 ? month + 9 : month - 3; break;
      case 'ArrowDown':  next = month >= 10 ? month - 9 : month + 3; break;
      case 'Enter':
      case ' ':
        event.preventDefault();
        this.selectMonth(month);
        return;
      case 'Escape':
        event.preventDefault();
        this.closePopover();
        return;
      default:
        return;
    }
    if (next !== null) {
      event.preventDefault();
      this.focusedMonthInView.set(next);
      // Ajustar año si cruzamos el borde (Diciembre → Enero del año siguiente).
      if (month === 12 && next === 1) {
        this.viewYear.update((y) => y + 1);
        this.focusedYearInView.update((y) => y + 1);
      } else if (month === 1 && next === 12) {
        this.viewYear.update((y) => y - 1);
        this.focusedYearInView.update((y) => y - 1);
      }
    }
  }

  protected onYearsKeydown(event: KeyboardEvent, year: number): void {
    let next: number | null = null;
    switch (event.key) {
      case 'ArrowLeft':  next = year - 1; break;
      case 'ArrowRight': next = year + 1; break;
      case 'ArrowUp':    next = year - 3; break;
      case 'ArrowDown':  next = year + 3; break;
      case 'Enter':
      case ' ':
        event.preventDefault();
        this.selectYear(year);
        return;
      case 'Escape':
        event.preventDefault();
        this.closePopover();
        return;
      default:
        return;
    }
    if (next !== null) {
      event.preventDefault();
      this.focusedYearInView.set(next);
      // Saltar a la década visible si el cursor sale del rango mostrado.
      const decadeStart = Math.floor(this.viewYear() / 10) * 10;
      if (next < decadeStart - 1 || next > decadeStart + 10) {
        this.viewYear.set(next);
      }
    }
  }

  protected focusDay(date: Date): void {
    this.focusedDate.set(date);
    if (date.getMonth() + 1 !== this.viewMonth() || date.getFullYear() !== this.viewYear()) {
      this.viewYear.set(date.getFullYear());
      this.viewMonth.set(date.getMonth() + 1);
    }
  }

  // ── Cierre externo (Esc) ─────────────────────────────────────────

  @HostListener('document:keydown.escape')
  protected onEscape(): void {
    if (this.open()) {
      this.closePopover();
    }
  }
}

// ── Helpers ──────────────────────────────────────────────────────────

function toIso(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

/** Inserta las barras de `DD/MM/AAAA` mientras el usuario teclea dígitos. */
function maskLocalDate(raw: string): string {
  const digits = raw.replace(/\D/g, '').slice(0, 8);
  if (digits.length <= 2) return digits;
  if (digits.length <= 4) return `${digits.slice(0, 2)}/${digits.slice(2)}`;
  return `${digits.slice(0, 2)}/${digits.slice(2, 4)}/${digits.slice(4)}`;
}

/** Posición del caret tras `count` dígitos en una cadena ya enmascarada. */
function caretIndexAfterDigits(masked: string, count: number): number {
  if (count <= 0) return 0;
  let seen = 0;
  for (let i = 0; i < masked.length; i += 1) {
    if (/\d/.test(masked[i] ?? '')) {
      seen += 1;
      if (seen === count) return i + 1;
    }
  }
  return masked.length;
}

function formatIsoToLocal(iso: string): string {
  if (!iso) return '';
  const match = iso.match(ISO_RE);
  if (!match) return '';
  return `${match[3]}/${match[2]}/${match[1]}`;
}

function addDays(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
}

function addMonths(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth() + n, d.getDate());
}

function monthIsInRange(
  year: number,
  month: number,
  minIso: string | null,
  maxIso: string | null,
): boolean {
  if (minIso === null && maxIso === null) return true;
  const firstOfMonth = toIso(new Date(year, month - 1, 1));
  const lastOfMonth = toIso(new Date(year, month, 0));
  if (minIso !== null && lastOfMonth < minIso) return false;
  if (maxIso !== null && firstOfMonth > maxIso) return false;
  return true;
}

function yearIsInRange(
  year: number,
  minIso: string | null,
  maxIso: string | null,
): boolean {
  if (minIso === null && maxIso === null) return true;
  const firstOfYear = toIso(new Date(year, 0, 1));
  const lastOfYear = toIso(new Date(year, 11, 31));
  if (minIso !== null && lastOfYear < minIso) return false;
  if (maxIso !== null && firstOfYear > maxIso) return false;
  return true;
}