// Boletín informativo — traducción fiel de docs/pdf/plantilla-reporte.html
// (1.er y 2.º Momento) y docs/pdf/planilla-reporte-final.html (3.er Momento).
// Carta, blanco y negro, bordes finos, modos compactos y firmas.

#set page(paper: "us-letter", margin: (x: 0.40in, y: 0.30in))
#set text(font: "Carlito", size: 10pt, fill: black)
#set par(leading: 0.32em, spacing: 0.35em)

#let data = json("/data.json")

#let rule = 0.75pt
#let band-gray = rgb(191, 191, 191)
#let scale-gray = rgb(235, 241, 222)

#let scale-data = (
  ("CONSOLIDADO CON EXCELENCIA", "Excelente", "El estudiante en su proceso de ensenanza aprendizaje alcanzo todas las competencias y en algunos casos supero las expectativas previstas."),
  ("CONSOLIDADO", "Bien", "El estudiante durante su proceso de ensenanza aprendizaje alcanzo la mayoria de las competencias previstas."),
  ("EN PROCESO DE CONSOLIDACION", "Regular", "El estudiante durante su proceso de ensenanza aprendizaje alcanzo algunas de las competencias previstas, pero requiere un proceso de nivelacion para alcanzar el resto."),
  ("PROCESOS MINIMOS", "Aceptable", "El estudiante durante su proceso de ensenanza aprendizaje alcanzo minimas competencias y requiere mayor esfuerzo y dedicacion en nivelacion."),
)

#let legal-items = (
  "El alumno alcanzo todas las competencias y en algunos casos supero las expectativas para el grado.",
  "El alumno alcanzo todas las competencias previstas para el grado.",
  "El alumno alcanzo la mayoria de las competencias previstas para el grado.",
  "El alumno alcanzo algunas de las competencias previstas para el grado, pero requiere de un proceso de nivelacion al inicio del nuevo ano escolar para alcanzar las restantes.",
  "El alumno no logro adquirir las competencias minimas requeridas para ser promovido al grado inmediatamente superior.",
)

#let data-row(pairs) = {
  let cols = ()
  let cells = ()
  for pair in pairs {
    cols += (auto, 1fr)
    cells += (strong(pair.at(0)), pair.at(1))
  }
  grid(columns: cols, column-gutter: 5pt, row-gutter: 1pt, ..cells)
}

#let scale-table(pad) = {
  let rows = ()
  for row in scale-data {
    rows += (strong(row.at(0)), align(center, row.at(1)), row.at(2))
  }
  table(
    columns: (20%, 14%, 66%),
    stroke: rule,
    inset: pad,
    table.header(
      table.cell(colspan: 3, fill: scale-gray, strong[ESCALA]),
      align(center, strong[INDICADORES]),
      align(center, strong[PROCESO]),
      align(center, strong[CRITERIOS]),
    ),
    ..rows,
  )
}

#let subject-block(subject, pad) = {
  let rows = ()
  if subject.indicators.len() == 0 {
    rows = (table.cell(colspan: 2, align(center)[Sin notas registradas para este periodo.]),)
  } else {
    for indicator in subject.indicators {
      rows += (indicator.label, align(center, indicator.value))
    }
  }
  block(above: 6pt, below: 0pt)[
    #table(
      columns: (86%, 14%),
      stroke: rule,
      inset: pad,
      table.cell(colspan: 2, fill: band-gray, strong(subject.name)),
      table.header(align(center, strong[Competencias]), align(center, strong[Proceso])),
      ..rows,
    )
  ]
  if subject.observation != none {
    block(above: 6pt, below: 0pt)[
      #table(
        columns: (100%,),
        stroke: rule,
        inset: pad,
        table.header(align(center, strong[Observaciones del Lapso])),
        subject.observation,
      )
    ]
  }
}

#let final-summary(r, pad) = {
  block(stroke: rule, inset: pad + 0.5pt, above: 6pt, below: 0pt, breakable: false)[
    #align(center, strong[RESUMEN FINAL CON LITERAL])
    #par(justify: true)[Quien suscribe, #r.director_name, titular de la Cedula de Identidad N. V-#r.director_document, Director del plantel, hace constar que el(la) estudiante #r.student_name, CI/CE: #r.student_document, cursante del Grado #r.grade, Seccion "#r.section", es promovido(a) al grado inmediato superior previo cumplimiento de los requisitos establecidos en la normativa legal vigente, con el literal final: #r.final_value.]
    #par(justify: true)[Segun el Reglamento General de la Ley Organica de Educacion (2003, agosto 28), en su articulo 108 se establece que la expresion cualitativa de la evaluacion de los alumnos de las dos primeras etapas de educacion basica se hara de manera descriptiva, en forma global y en terminos literales, de la siguiente forma:]
    #enum(numbering: "A)", ..legal-items)
  ]
}

#let signature-grid(gap) = {
  block(above: gap, below: 0pt)[
    #grid(
      columns: (1fr, 1fr, 1fr),
      column-gutter: 6pt,
      ..("Representante", "Docente", "Direccion").map(label => align(center)[
        #line(length: 100%, stroke: rule)
        #strong(label)
      ]),
    )
  ]
}

// Membrete configurable: solo se pintan las líneas que el plantel tiene.
#let institution-lines(i) = {
  let lines = ([#i.country_header],)
  if i.school_name != none { lines += ([#i.school_name],) }
  lines += ([#i.ministry_header],)
  let extras = ()
  if i.tax_id != none { extras += ([RIF. #i.tax_id],) }
  if i.dea_code != none { extras += ([Codigo DEA: #i.dea_code],) }
  if i.location != none { extras += ([#i.location],) }
  if extras.len() > 0 { lines += (extras.join([#h(18pt)]),) }
  lines.join(linebreak())
}

#let report(r) = {
  let i = data.institution
  let strong-mode = r.compact == "strong"
  let compact-mode = r.compact == "compact" or strong-mode
  let base-size = if strong-mode { 8.8pt } else if compact-mode { 9.2pt } else { 10pt }
  let pad = if strong-mode { 2pt } else if compact-mode { 2.4pt } else { 3.5pt }
  let title-size = if strong-mode { 15pt } else if compact-mode { 16.5pt } else { 20pt }
  let sig-gap = if strong-mode { 22pt } else if compact-mode { 34pt } else { 68pt }
  let logo-size = if strong-mode { 46pt } else { 52pt }

  set text(size: base-size)
  set par(leading: if strong-mode { 0.26em } else if compact-mode { 0.28em } else { 0.32em })

  if i.has_logo {
    grid(
      columns: (logo-size + 4pt, 1fr),
      image(i.logo_path, width: logo-size),
      align(center, institution-lines(i)),
    )
  } else {
    align(center, institution-lines(i))
  }

  align(center, text(size: title-size, weight: "bold")[#upper[Boletin Informativo]])

  data-row((
    ("Nombre y Apellido del Estudiante:", r.student_name),
    ("CE/CI:", r.student_document),
  ))
  data-row((
    ("Ano Escolar:", r.school_year),
    ("Grado:", r.grade),
    ("Seccion:", [#"\""#r.section#"\""]),
  ))
  data-row((
    ("Momento:", r.moment),
    ("Periodo desde:", r.month_start),
    ("hasta:", r.month_end),
  ))
  data-row((
    ("Nombre del Docente:", r.teacher_name),
    ("CI:", r.teacher_document),
  ))

  block(above: 6pt, below: 0pt)[
    #scale-table(pad)
  ]

  for subject in r.subjects {
    subject-block(subject, pad)
  }

  if r.kind == "final" {
    final-summary(r, pad)
  }

  block(above: 8pt, below: 0pt)[
    #strong[Dias Habiles:] N/A #h(18pt) #strong[Fecha:] #data.date
    #h(18pt)
    #box(stroke: 0.75pt + gray, inset: (x: 16pt, y: 2pt))[Sello]
  ]

  signature-grid(sig-gap)
}

#for (index, r) in data.reports.enumerate() {
  if index > 0 { pagebreak(weak: true) }
  report(r)
}
