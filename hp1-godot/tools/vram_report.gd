extends SceneTree
## Analiza volcados VRAM PPM (1024x512) del runtime PS1 sin abrir el editor.
##
## Uso:
##   godot --headless --path hp1-godot -s res://tools/vram_report.gd -- <dir|ppm>...
##
## Para cada volcado imprime, para las dos páginas de display (0,0) y (0,256):
## porcentaje de píxeles no negros, luminancia media y diferencia con el
## volcado anterior. Sirve para detectar frames negros, congelados o animados
## de forma determinista (sin capturas manuales).

const PAGE_W := 512
const PAGE_H := 256


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	print("[vram_report] args=", args.size())
	if args.is_empty():
		printerr("uso: -- <dir|ppm>...")
		quit(2)
		return

	var files := PackedStringArray()
	for a in args:
		if DirAccess.dir_exists_absolute(a):
			for f in DirAccess.get_files_at(a):
				if f.get_extension().to_lower() == "ppm":
					files.append(a.path_join(f))
		elif FileAccess.file_exists(a):
			files.append(a)
	files.sort()

	var prev := {}
	for path in files:
		var img := _load_ppm(path)
		if img == null:
			printerr("no se pudo leer ", path)
			continue
		var row := path.get_file()
		for page in 2:
			var y0 := page * PAGE_H
			var stats := _stats(img, y0)
			var diff := -1.0
			if prev.has(page):
				diff = _diff(img, prev[page], y0)
			prev[page] = img.duplicate()
			print("%-22s page%d  nonblack=%5.1f%%  luma=%5.1f  diff=%s" % [
				row, page, stats.x, stats.y,
				("n/a" if diff < 0.0 else "%.1f%%" % diff),
			])
	quit(0)


func _load_ppm(path: String) -> Image:
	var f := FileAccess.open(path, FileAccess.READ)
	if f == null:
		return null
	# Cabecera: P6 <w> <h> <max>\n (los comentarios no aparecen en estos dumps).
	var magic := f.get_line().strip_edges()
	if magic != "P6":
		return null
	var dims := f.get_line().strip_edges().split(" ", false)
	if dims.size() < 2:
		return null
	var w := int(dims[0])
	var h := int(dims[1])
	var _max := int(f.get_line())
	var data := f.get_buffer(w * h * 3)
	if data.size() != w * h * 3:
		return null
	return Image.create_from_data(w, h, false, Image.FORMAT_RGB8, data)


func _stats(img: Image, y0: int) -> Vector2:
	var nz := 0
	var luma := 0.0
	var total := 0
	for y in range(y0, y0 + PAGE_H, 4):
		for x in range(0, PAGE_W, 4):
			var c := img.get_pixel(x, y)
			var l := (c.r + c.g + c.b) / 3.0
			luma += l
			if l > 0.03:
				nz += 1
			total += 1
	return Vector2(100.0 * nz / total, 100.0 * luma / total)


func _diff(a: Image, b: Image, y0: int) -> float:
	var changed := 0
	var total := 0
	for y in range(y0, y0 + PAGE_H, 4):
		for x in range(0, PAGE_W, 4):
			if not a.get_pixel(x, y).is_equal_approx(b.get_pixel(x, y)):
				changed += 1
			total += 1
	return 100.0 * changed / total
