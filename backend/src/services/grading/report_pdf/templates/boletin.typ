#set page(paper: "us-letter", margin: (x: 0.40in, y: 0.30in))
#set text(font: "Carlito", size: 10pt)

#let data = json("/data.json")

#image("/logo.png", width: 52pt)
#data.nombre
