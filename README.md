<div align="center">

<img src="https://i.postimg.cc/6qYj5k6t/logo.jpg" width="120" alt="Logo de ChiChi Code">

# ChiChi Code

**Editor de código ligero, escrito en Rust, para que tu equipo no sufra al programar.**

![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![Linux](https://img.shields.io/badge/Linux-000000?style=for-the-badge&logo=linux&logoColor=white)
[![Discord](https://img.shields.io/badge/Discord-000000?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/XGDr2QcvKw)
[![Estrellas](https://img.shields.io/github/stars/Vi0ck/ChiChi-Code?style=for-the-badge&color=000000&logo=github)](https://github.com/Vi0ck/ChiChi-Code/stargazers)
[![Web Oficial](https://img.shields.io/badge/Web%20Oficial-000000?style=for-the-badge&logo=googlechrome&logoColor=white)](https://vi0ck.github.io/ChiChiCode-Pg/)


<img src="https://i.postimg.cc/yxVpK1HW/captura.png" alt="Captura de ChiChi Code">

</div>

## Proyecto

ChiChi Code antepone la velocidad a las extensiones y a las interfaces recargadas. Su prioridad es que tu computadora no colapse al abrir el editor ni al trabajar con archivos extensos.

**¿Cómo nació?** Una madrugada de aburrimiento, al intentar programar en un equipo que apenas soportaba Linux, y de la necesidad de optimización que comparte todo usuario de Linux.

**¿A quién va dirigido?** A quien trabaja en local y busca comodidad y rapidez. Si necesitas extensiones para trabajar en remoto o en un VPS, ChiChi Code todavía no es para ti.

**¿Por qué ChiChi y no otro?** No pretende competir con nadie: es un gusto y un capricho personal.

## Funciones

- **Edición:** sangría automática por lenguaje, resaltado de sintaxis, pestañas y vista dividida.
- **Proyectos:** lista de proyectos recientes, cada uno con sus archivos abiertos.
- **Rendimiento:** en archivos de más de 1.500 líneas solo se dibuja el tramo cercano a lo que ves, y las pestañas ocultas sin cambios se descargan de memoria.
- **Herramientas:** búsqueda y reemplazo, búsqueda en el proyecto, ejecución de archivos, estado de Git y comandos simples.
- **Diagrama de dependencias** para Rust, Python, JavaScript y TypeScript.
- **requirements.txt** generado y actualizado para proyectos en Python.
- **Estilo configurable** con un archivo CSS sencillo.

## Instalación

Necesitas Linux, una versión reciente de [Rust](https://rustup.rs) y, para generar requirements, Python 3.10 o superior. En Ubuntu, Debian o Kali:

```bash
sudo apt install git libgtk-3-dev
git clone https://github.com/Vi0ck/ChiChi-Code
cd ChiChi-Code
cargo install --path .
chichi-code ruta/de/tu/proyecto
```

## Atajos

| Atajo | Acción |
|---|---|
| `Ctrl+N` / `O` / `S` / `W` | Nuevo, abrir, guardar, cerrar |
| `Ctrl+Shift+T` | Reabrir el último archivo cerrado |
| `Ctrl+P` | Abrir un archivo por nombre |
| `Ctrl+F` / `Ctrl+Shift+F` | Buscar en el archivo o en el proyecto |
| `Ctrl+G` | Ir a una línea (`:42`) |
| `Ctrl+/` | Comentar o descomentar |
| `F5` | Ejecutar el archivo |
| `Ctrl+B` / `Ctrl+J` | Explorador, panel de comandos |
| `Ctrl+\` | Dividir la vista |
| `Ctrl+AvPág` | Siguiente pestaña |
| `Ctrl+D` | Diagrama del proyecto |
| `Ctrl+R` | Actualizar requirements.txt |

## Personalización

El botón ⚙ abre `~/.config/chichi-code/style.css`. Los cambios se aplican al guardar.

```css
editor   { background: #000000; color: #cccccc; font-size: 14px; }
panel    { background: #0c0c0c; }
accent   { color: #264f78; }
typing   { color: #c586c0; display: flex; }
tree     { position: left; width: 200px; display: flex; }
terminal { height: 180px; display: none; }
```

Es un subconjunto de CSS: solo admite estas reglas y colores en formato `#rrggbb`.

## Limitaciones conocidas

- No admite extensiones, trabajo remoto, autocompletado inteligente ni depurador.
- El panel de comandos no es interactivo y muestra la salida cuando el proceso termina.
- En archivos grandes, `Ctrl+A` selecciona solo el tramo cargado, el historial de deshacer se reinicia al cambiar de tramo y el resaltado de textos o comentarios de varias líneas puede fallar.

## Hoja de ruta

- [ ] Versión `.exe` para Windows (2027)
- [ ] Terminal interactiva
- [ ] Autocompletado mediante LSP

## Contribuir

Las propuestas y los informes de errores son bienvenidos en [Issues](https://github.com/Vi0ck/ChiChi-Code/issues) y en [Discord](https://discord.gg/XGDr2QcvKw). Antes de enviar cambios, comprueba que `cargo build` termine sin errores.

## Licencia

Consulta el archivo [LICENSE](LICENSE).

---

<div align="center">

**Si ChiChi Code te resulta útil, ¿podrías darle una ⭐ al repositorio?**

</div>
