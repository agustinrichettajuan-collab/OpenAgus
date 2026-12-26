<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logos/openmapper-wordmark-light.svg">
    <img alt="Open Agus" src="assets/logos/openmapper-wordmark-dark.svg" width="420">
  </picture>
</p>

<h3 align="center">Editor de mapas para openOMSI y OMSI 2</h3>
<p align="center">Hecho sobre la base de <a href="https://github.com/turbo-devv/openMapper">openMapper</a></p>

<p align="center">
  <a href="https://github.com/agustinrichettajuan-collab/OpenAgus/releases/latest"><img alt="Versión" src="https://img.shields.io/github/v/release/agustinrichettajuan-collab/OpenAgus?label=versi%C3%B3n&color=1f6feb&style=for-the-badge"></a>
  <img alt="Windows de 64 bits" src="https://img.shields.io/badge/windows-64%20bits-2f6f9e?style=for-the-badge">
  <a href="LICENSE"><img alt="Licencia AGPL-3.0" src="https://img.shields.io/badge/licencia-AGPL--3.0-57606a?style=for-the-badge"></a>
</p>

<h3 align="center"><a href="https://github.com/agustinrichettajuan-collab/OpenAgus/releases/latest">⬇ Descargar la última versión</a></h3>

![La vista de juego de Open Agus](docs/img/vista-de-juego.png)

## Qué es

**Open Agus** es un editor para hacer mapas de colectivos. Dibujás las calles, ponés edificios,
paradas y líneas, y probás el mapa manejando. Es una versión modificada de openMapper, con funciones
pensadas para los mapas argentinos.

## Qué suma

- **Vista de juego**: calles y herramientas en un panel abajo, con tarjetas para elegir.
- **Cruces**: se arman solos y se pueden mover y editar; rotondas, boulevards, ochavas y semáforos.
- **Puentes, bajo niveles y túneles**: subís o bajás la calle mientras la dibujás.
- **Metrobus y paradas**: paradores, dársenas y refugios.
- **Pasos a nivel**: barreras, luces y campana.
- **Edificios de una zona**: con fotos reales de frentes, o con tu propia carpeta de objetos.
- **Líneas de colectivo**: los recorridos de Buenos Aires para seguirlos en el mapa.
- **Reemplazar calles, cambiar el sentido, postes de luz y cables**: con un clic.

Todo lo que ya trae openMapper está en [docs/FEATURES.md](docs/FEATURES.md) (en inglés).

## Cómo instalarlo

1. Bajá el `.zip` de la [última versión](https://github.com/agustinrichettajuan-collab/OpenAgus/releases/latest) y descomprimilo.
2. Abrí `openmapper.exe` y elegí la carpeta de tu OMSI 2.
3. Las versiones nuevas te las avisa el programa.

Necesitás tener OMSI 2 instalado. El editor nunca escribe en esa carpeta: tus mapas se guardan aparte,
en la carpeta de contenido de openOMSI.

> [!NOTE]
> El programa todavía está en desarrollo y puede tener errores. Guardá una copia de los mapas que te importan.

## Novedades

Los cambios de cada versión están en [NOVEDADES.md](NOVEDADES.md) y en
[Releases](https://github.com/agustinrichettajuan-collab/OpenAgus/releases).

## Créditos y licencia

Open Agus es una versión modificada de [openMapper](https://github.com/turbo-devv/openMapper), de
turbo-devv y sus colaboradores, y usa partes de [openOMSI](https://github.com/openOMSI-org/openOMSI).
No es la versión oficial: los errores de Open Agus se avisan
[acá](https://github.com/agustinrichettajuan-collab/OpenAgus/issues), no en el proyecto original.

Para apoyar a los autores de openMapper: [Buy Me a Coffee](https://buymeacoffee.com/usonskyyy) ·
[Ko-fi](https://ko-fi.com/usonance).

Licencia [GNU AGPL v3](LICENSE) (`AGPL-3.0-only`), la misma de openMapper y openOMSI.
Copyright (c) 2026 openOMSI contributors. Los archivos con su propio aviso de licencia la conservan.

El logo y los textos usan la letra [Inter](https://rsms.me/inter/) (SIL Open Font License) y los iconos son
[Material Symbols](https://fonts.google.com/icons) de Google (Apache 2.0). Los frentes de los edificios
(`assets/barrio`) son fotos de Wikimedia Commons con licencias CC BY y CC BY-SA:
[AUTORES.txt](assets/barrio/AUTORES.txt) nombra a cada autor.

## Para programadores

Está hecho en Rust. `cargo run --release` lo compila y lo abre. Más datos en
[CONTRIBUTING.md](CONTRIBUTING.md) y en la carpeta [docs](docs).
