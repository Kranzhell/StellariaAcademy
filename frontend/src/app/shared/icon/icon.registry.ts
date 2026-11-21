/**
 * Registro de iconos SVG en línea (trazos estilo Lucide, 24×24).
 *
 * Cada entrada es la LISTA DE TRAZOS `d` de los `<path>` que componen el
 * icono. Se conservan los mismos nombres ligature de Material Symbols para
 * que los arrays `icon: '...'` existentes sigan siendo válidos sin cambios.
 *
 * No se usa `innerHTML` ni `DomSanitizer`: el componente renderiza los paths
 * de forma nativa con `@for`.
 */
export const ICON_PATHS = {
  add: ['M12 5v14', 'M5 12h14'],
  arrow_back: ['M19 12H5', 'M12 19l-7-7 7-7'],
  arrow_forward: ['M5 12h14', 'M12 5l7 7-7 7'],
  assignment_ind: [
    'M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2',
    'M12 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z',
    'M9 20v-1.5a3.5 3.5 0 0 1 7 0V20',
  ],
  badge: [
    'M12 3l2.2 1.8 2.9-.3.8 2.8 2.3 1.7-1 2.8 1 2.8-2.3 1.7-.8 2.8-2.9-.3L12 21l-2.2-1.8-2.9.3-.8-2.8L3.8 15l1-2.8-1-2.8 2.3-1.7.8-2.8 2.9.3L12 3Z',
    'M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z',
  ],
  block: ['M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z', 'M5.6 5.6l12.8 12.8'],
  calendar_month: [
    'M5 5h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Z',
    'M8 3v4',
    'M16 3v4',
    'M3 10h18',
    'M8 14h2',
    'M14 14h2',
    'M8 18h2',
    'M14 18h2',
  ],
  calendar_today: [
    'M5 5h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Z',
    'M8 3v4',
    'M16 3v4',
    'M3 10h18',
    'M11 14h4v4h-4z',
  ],
  calendar_view_week: [
    'M5 5h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Z',
    'M8 3v4',
    'M16 3v4',
    'M3 10h18',
    'M9 10v11',
    'M15 10v11',
  ],
  check_circle: ['M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z', 'M8 12l2.5 2.5L16 9'],
  chevron_left: ['M15 18l-6-6 6-6'],
  chevron_right: ['M9 18l6-6-6-6'],
  close: ['M18 6L6 18', 'M6 6l12 12'],
  delete: [
    'M4 7h16',
    'M10 4h4',
    'M6 7l1 13a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-13',
    'M10 11v6',
    'M14 11v6',
  ],
  description: [
    'M6 3h8l5 5v13a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Z',
    'M14 3v5h5',
    'M8 13h8',
    'M8 17h6',
  ],
  download: ['M12 3v12', 'M7 10l5 5 5-5', 'M4 19h16'],
  edit: ['M4 20h4L19 9a2.1 2.1 0 0 0-3-3L5 17v3Z', 'M14 6l3 3'],
  edit_note: ['M4 20h4L19 9a2.1 2.1 0 0 0-3-3L5 17v3Z', 'M14 6l3 3', 'M4 13h3'],
  error: ['M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z', 'M12 8v5', 'M12 16h.01'],
  expand_more: ['M6 9l6 6 6-6'],
  fact_check: [
    'M9 4H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2h-3',
    'M9 4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v1a1 1 0 0 1-1 1h-4a1 1 0 0 1-1-1V4Z',
    'M9 14l2 2 4-4',
  ],
  family_restroom: [
    'M8 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z',
    'M2 21v-1.5A4.5 4.5 0 0 1 6.5 15h3A4.5 4.5 0 0 1 14 19.5V21H2Z',
    'M17 10a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z',
    'M15 15c2.5 0 6 1 6 4v2h-4',
  ],
  filter_alt: ['M4 6h16l-6 7v5l-4 2v-7L4 6Z'],
  filter_alt_off: ['M4 6h16l-6 7v5l-4 2v-7L4 6Z', 'M3 3l18 18'],
  folder_zip: [
    'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z',
    'M12 11v6',
    'M10 12h4',
    'M10 16h4',
  ],
  grade: ['M12 3l2.8 5.7 6.2.9-4.5 4.4 1 6.2-5.5-2.9-5.5 2.9 1-6.2L3 9.6l6.2-.9L12 3Z'],
  grid_on: ['M4 4h7v7H4z', 'M13 4h7v7h-7z', 'M4 13h7v7H4z', 'M13 13h7v7h-7z'],
  groups: [
    'M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Z',
    'M2 20v-1.5A4.5 4.5 0 0 1 6.5 14h5A4.5 4.5 0 0 1 16 18.5V20H2Z',
    'M16 4.5a3.5 3.5 0 0 1 0 7',
    'M18 14a4.5 4.5 0 0 1 4 4.5V20h-4',
  ],
  how_to_reg: [
    'M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z',
    'M4 21v-1a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v1H4Z',
    'M9 15l2 2 4-4',
  ],
  info: ['M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z', 'M12 11v5', 'M12 8h.01'],
  key: ['M14 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z', 'M11 13l-7 7', 'M5 17l2 2', 'M8 14l2 2'],
  keyboard_double_arrow_left: ['M17 18l-6-6 6-6', 'M11 18l-6-6 6-6'],
  keyboard_double_arrow_right: ['M7 18l6-6-6-6', 'M13 18l6-6-6-6'],
  library_add: ['M4 5v14', 'M8 5v14', 'M12 5l4 14', 'M17 8h5', 'M19.5 5.5v5'],
  link_off: [
    'M10 13a5 5 0 0 0 7 0l2-2a5 5 0 0 0-7-7l-1 1',
    'M14 11a5 5 0 0 0-7 0l-2 2a5 5 0 0 0 7 7l1-1',
    'M3 3l18 18',
  ],
  lock: [
    'M6 11h12a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2Z',
    'M8 11V7a4 4 0 0 1 8 0v4',
  ],
  lock_open: [
    'M6 11h12a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2Z',
    'M8 11V7a4 4 0 0 1 7.5-2',
  ],
  logout: ['M10 4H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h4', 'M15 8l4 4-4 4', 'M19 12H9'],
  manage_accounts: [
    'M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z',
    'M4 21v-1a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v1H4Z',
    'M19 6v6',
    'M16 9h6',
  ],
  meeting_room: ['M4 5h16v11H4z', 'M9 16v3', 'M15 16v3', 'M2 20h20', 'M12 8v5', 'M9.5 10.5h5'],
  menu: ['M4 7h16', 'M4 12h16', 'M4 17h16'],
  menu_book: ['M12 6c-2-1.5-4.5-2-7-2v14c2.5 0 5 .5 7 2 2-1.5 4.5-2 7-2V4c-2.5 0-5 .5-7 2Z', 'M12 6v14'],
  person_add: [
    'M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z',
    'M2 21v-2a5 5 0 0 1 5-5h4a5 5 0 0 1 5 5v2H2Z',
    'M19 8v6',
    'M16 11h6',
  ],
  person_search: [
    'M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z',
    'M2 21v-2a5 5 0 0 1 7-4.6',
    'M16 12a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z',
    'M19 19l3 3',
  ],
  progress_activity: ['M12 3a9 9 0 1 1-9 9'],
  publish: ['M12 16V4', 'M7 9l5-5 5 5', 'M4 16v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3'],
  radio_button_unchecked: ['M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z'],
  refresh: [
    'M20 11a8 8 0 0 0-14-5L4 8',
    'M4 4v4h4',
    'M4 13a8 8 0 0 0 14 5l2-2',
    'M20 20v-4h-4',
  ],
  schedule: ['M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z', 'M12 7v5l3 2'],
  school: ['M12 4L2 9l10 5 10-5-10-5Z', 'M5 11v5c0 1.7 3.1 3 7 3s7-1.3 7-3v-5', 'M22 9v6'],
  search_off: ['M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12Z', 'M15.5 15.5L21 21', 'M3 3l18 18'],
  space_dashboard: ['M4 4h7v7H4z', 'M13 4h7v5h-7z', 'M13 11h7v9h-7z', 'M4 13h7v7H4z'],
  stacked_bar_chart: ['M4 20V10h4v10H4Z', 'M10 20V4h4v16h-4Z', 'M16 20v-7h4v7h-4Z', 'M2 20h20'],
  summarize: [
    'M5 4h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1Z',
    'M8 9h8',
    'M8 13h8',
    'M8 17h5',
  ],
  table_rows: [
    'M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1Z',
    'M3 10h18',
    'M3 15h18',
  ],
  task_alt: ['M9 11l2 2 4-4', 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z'],
  visibility: ['M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6Z', 'M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z'],
  visibility_off: [
    'M3 3l18 18',
    'M10.6 6.2A9.8 9.8 0 0 1 12 6c6.5 0 10 6 10 6a17 17 0 0 1-3.2 3.6',
    'M6.7 7.7C3.9 9.3 2 12 2 12s3.5 6 10 6a9.7 9.7 0 0 0 4-.8',
    'M9.9 9.9a3 3 0 0 0 4.2 4.2',
  ],
  workspace_premium: [
    'M12 3l8 4.5v9L12 21l-8-4.5v-9L12 3Z',
    'M12 8l1.3 2.7 3 .4-2.2 2.1.5 3-2.6-1.4-2.6 1.4.5-3-2.2-2.1 3-.4L12 8Z',
  ],
} as const satisfies Record<string, readonly string[]>;

/** Nombre de icono disponible en el registro. */
export type IconName = keyof typeof ICON_PATHS;
