# Build-time only; the distributed viewer is native Rust.
from pathlib import Path
from PIL import Image
root = Path(__file__).resolve().parent
out = root / "generated"
out.mkdir(exist_ok=True)
icon = Image.open(root / "blueirisviewer.png").convert("RGBA")
icon = icon.resize((256, 256), Image.Resampling.LANCZOS)
icon.save(out / "blueirisviewer.ico", sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
icon.save(out / "blueirisviewer.icns")
icon.save(out / "blueirisviewer.png")
