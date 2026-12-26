# Novedades de OpenAgus

Cada versión lleva acá sus notas. Cuando `Cargo.toml` trae una versión nueva, GitHub arma el
programa y publica el release con el texto de su sección y las imágenes de
`docs/capturas/<versión>/`, en el orden y con los textos de su `pies.txt`.

## 0.8.7 - 2026-12-26

### Armar el mapa con un amigo, aunque tengan mods distintos
- **Si uno pone en el mapa una casa, un cartel o una calle de un mod que el otro no tiene instalado, al otro le llega sola**, con su modelo y sus texturas. Sirve para los dos lados.
- **Solo se pasa lo que está puesto en el mapa**, y de cada mod solo los archivos de ese objeto. El resto del mod no se manda.
- **Llega de a poco, de fondo**, para que no se tilde: un objeto por vez y con pausas. Lo que van editando va primero.
- **No toca nada de lo que tenés instalado.** Lo que llega se guarda en la carpeta de contenido de Open Agus, y si ya tenés un archivo con ese nombre queda el tuyo.
- La ventana de Multijugador dice cuántos faltan llegar y cuáles no tiene nadie.
- Se puede apagar con «Pasar los objetos de mods que uno tiene y al otro le faltan».

### A tener en cuenta
- **Los dos tienen que tener la 0.8.7.** Con versiones distintas no conecta, y avisa.
- Si usan complementos pagos, destilden esa opción: esos los tiene que comprar cada uno.
- Los colectivos y los autos del tráfico no se pasan, solo lo que se pone en el mapa.
- Se probó con dos editores en una misma máquina, cada uno con su OMSI y sus mods. Falta probarlo entre dos casas por internet.

## 0.8.6 - 2026-12-26

### Armar el mapa con un amigo (Archivo > Multijugador)
- **Tu amigo ve las mismas calles que vos.** Antes viajaba solo el mapa: las calles, cruces, edificios y paradas que crea Open Agus quedaban en la computadora del que los hizo, y al otro le faltaban. Ahora los archivos pasan solos de una computadora a la otra, con sus texturas y fotos.
- **Pueden trabajar los dos en la misma cuadra a la vez.** Antes, si los dos tocaban el mismo tile al mismo tiempo, a uno se le deshacía lo que había hecho. Ahora se junta el trabajo de los dos.
- **Si los dos cambian la misma calle o el mismo objeto**, queda lo del primero. Al otro le avisa y le guarda una copia de lo suyo.
- **Deshacer saca solo lo tuyo**, aunque tu amigo haya seguido trabajando en el mismo lugar.
- **La ubicación real del mapa también se comparte**, así los dos usan la misma foto satelital y pueden generar calles y edificios del mismo lugar.
- La ventana muestra cuántos archivos faltan llegar y **la lista de objetos de mods que le faltan a cada uno**.

### Arreglado
- Los dos programas podían darles el mismo número a dos objetos distintos, y uno de los dos se perdía.

### Cómo se usa
- Uno abre el mapa, va a Archivo > Multijugador, pone una contraseña y elige si es por la misma red o por internet. Le pasa al otro la dirección que aparece.
- El otro entra a la misma ventana, pega la dirección y la contraseña, y se conecta.

### A tener en cuenta
- **Los dos tienen que tener la 0.8.6.** Con versiones distintas no conecta, y avisa.
- Los objetos de mods no se envían: cada uno tiene que tenerlos instalados.
- El mapa lo guarda el que lo abrió. Los horarios y el tráfico también los edita solo él.
- Se probó con dos editores conectados en una misma máquina, con carpetas separadas. Falta probarlo entre dos casas por internet.

## 0.8.5 - 2026-12-26

### Nuevo: calles de una zona
- **Marcás un rectángulo en el mapa y el programa arma las calles reales de ahí adentro.** Está en Mapa > «Calles de una zona…» y en la barra de carreteras. También puede hacer el mapa entero.
- **Cada calle se mide en la foto satelital**: el ancho, si tiene boulevard y si es de asfalto, hormigón o tierra. Los carriles y el sentido salen de OpenStreetMap.
- **Antes de armarlas te muestra la lista**, y podés corregir cada calle: ancho, carriles, piso, boulevard y vereda, o sacarla. El punto de color dice de dónde salió el ancho: verde si lo midió en la foto, amarillo si la tapan los árboles y usó el ancho típico.
- No arma nada encima de las calles que ya tenés: las nuevas se unen a las tuyas. Todo se deshace con un solo paso.
- Si querés, usa los tipos de calle que ya pusiste en tu mapa, donde coincidan los carriles y el ancho.

### Texturas reales
- **Las calles y veredas ahora se hacen con fotos de superficies de verdad**: asfalto gastado y con bacheos, hormigón en losas con brea en las juntas, adoquín y tierra. La pintura se ve gastada donde pasan las ruedas.
- **Calles como las de acá**: cordón cuneta de cemento, vereda distinta en cada casa, pasto con vereda angosta en los barrios, doble línea amarilla en las avenidas, y calle de tierra sin cordón.
- El generador de mapas de siempre también las usa. Se puede apagar con «Fotos de superficies reales».

### Pasos a nivel y paradas
- **Barandas rojas y blancas para los peatones**, en zigzag en cada vereda y con la franja amarilla antes de la vía. Se ponen solas al hacer un paso a nivel y se pueden sacar. Los peatones caminan por adentro.
- **Garita del guardabarrera**, opcional.
- **Refugio de cemento**, como el de Av. Eva Perón en Morón: pintado y descascarado, o con el cemento a la vista.

### A tener en cuenta
- La medición se probó con 13 calles de Morón y Castelar: midió 12. Donde hay árboles o sombras conviene mirar la lista.
- Las texturas nuevas son de Poly Haven, con licencia libre (CC0).
- Falta probarlo adentro de OMSI.

## 0.8.4 - 2026-12-26

### Nuevo
- **La vista de juego ahora está en todas las herramientas**, no solo en las carreteras: objetos, lógica de juego, normas de tránsito, terreno, pintura y tiles.
  - Abajo queda una barra con todas las herramientas, siempre a la vista.
  - Arriba de la barra salen las tarjetas con imagen de la herramienta elegida, y a la izquierda sus ajustes.
  - El mapa ocupa toda la ventana.
- **Objetos por tipo**: edificios, árboles y plantas, carteles y calle, vehículos, paradas, cruces, todo lo demás, y formas y luces. Tiene buscador, favoritos y el botón para copiar un objeto del mapa.
- **Al seleccionar algo, sus propiedades salen en una ficha a la derecha**, sin achicar el mapa.
- En la barra también están: todo lo que hay en el mapa, los archivos instalados, las propiedades y volver al panel de siempre.

### Cómo se cambia
- Para ponerla: botón «Vista de juego», arriba del panel izquierdo de cualquier herramienta, o en el menú Ver.
- Para sacarla: el último botón de la barra de abajo. El panel vuelve como estaba.

### A tener en cuenta
- Los objetos se separan por el nombre y la carpeta. Los que no dicen qué son quedan en «Todo lo demás», y el buscador los encuentra igual.

## 0.8.3 - 2026-12-26

### Nuevo: boulevares
- **Boulevares con un clic** en las calles que ya tenés (Carreteras > Boulevares): finitos de cemento, finitos con pasto en el medio, con pasto, con baldosas, y anchos de ladrillo para poner una parada. Otro clic lo cambia y otro lo saca. También podés dibujar calles nuevas que ya salgan con boulevard, y ponerle árboles.
- **No ensanchan la avenida.** El lugar sale de los carriles o de las veredas, como elijas, y no se pierde ningún carril. La calle crece solo donde no alcanza con ninguno de los dos.
- **Dársena para girar a la izquierda.** Clic en la calle cerca del cruce: la dársena se saca del boulevard, con sus flechas, y el semáforo queda con flecha para el giro.
- **Relleno donde la calle se abre en dos.** Cuando el boulevard llega a una bifurcación, el hueco entre las dos calles queda como una isla con cordón. Se hace solo, y también con un clic entre las dos calles.
- **Paradas en el boulevard**: entran en los que son anchos, del lado de la puerta del colectivo.

### Nuevo: paradas y postes
- **Paradas de provincia**: «Parada segura» y techo de chapa sobre dos caños pintados.
- **Más postes**: columna en Y, columna curva, faroles de uno y tres globos, torre con reflectores, poste de madera con cable trenzado, media tensión, dos postes con transformador y poste de teléfono.

### Nuevo: fotos en los edificios
- **Pegar capturas.** Hacé una captura (Impr Pant, o Windows + Shift + S) y pegala con Ctrl + V en la ventana de fotos, o con el edificio seleccionado. También está en el clic derecho.
- **Varias fotos en la misma pared**, por capas: se suben, se bajan y se sacan.
- **Punto por punto**: cada esquina de la foto se mueve por separado.
- **Recortar y enderezar**: ponés cuatro puntos en las esquinas del frente y queda derecho aunque la foto esté sacada de costado.

### Arreglado
- A veces una parte de un cruce recién hecho no se veía hasta mover otra cosa.

### A tener en cuenta
- La dársena necesita un boulevard de unos 3 m para no tocar el ancho de la calle. En los finitos, la calle se ensancha un poco antes del cruce.
- Si después movés las calles de una bifurcación rellena, hacé otro clic en el hueco para que se rehaga.
- Desde esta versión, cada release trae imágenes de lo nuevo.

## 0.8.2 - 2026-12-26

### Arreglado
- **Open Agus queda separado del openMapper original.** Los dos usaban el mismo archivo `openmapper.exe` y la misma configuración, y era fácil terminar en el otro programa.
  - El programa ahora es **`OpenAgus.exe`**.
  - Tiene su propia configuración. La primera vez copia la que ya tenías: carpeta de OMSI 2, favoritos, teclas y ventanas.
  - La primera vez pone un acceso directo **«Open Agus»** en el escritorio. Los accesos directos que tenías de Open Agus pasan a apuntar al nuevo.

### A tener en cuenta
- Si actualizás desde una versión anterior, el cambio de nombre se hace solo al abrirlo.
- Si tenés instalado el openMapper original, no se toca: es otro programa y se actualiza por su cuenta.

## 0.8.1 - 2026-12-25

### Nuevo
- **El programa ahora se llama Open Agus**: editor de mapas para openOMSI y OMSI 2, basado en openMapper. El nombre está en la ventana, en la pantalla de inicio, en «Acerca de» y en los textos.
- **Logo e icono propios.**
- **La página de GitHub está en español**, con qué suma Open Agus, cómo instalarlo y los créditos.

### A tener en cuenta
- El archivo se sigue llamando `openmapper.exe`, y el `.zip` también, para que las versiones que ya tenés instaladas se actualicen solas.
- La carpeta «openMapper» del contenido tampoco cambia: ahí están las calles, los cruces y los edificios de tus mapas.

## 0.8.0 - 2026-12-25

### Nuevo
- **Vista de juego para las carreteras.** Un panel abajo, como en un juego de ciudades: las calles y las herramientas en una fila, tarjetas con foto para elegir, y el mapa ocupa el resto de la ventana.
  - Se activa con el botón **«Vista de juego»**, arriba del panel «Carreteras». Para volver, tocá **«Volver al panel de siempre»**. El editor se acuerda de cuál usás.
  - Tiene favoritos, calles, avenidas, peatonales, vías, puentes y túneles, cruces, barreras, paradas, postes, sentidos y reemplazar.
  - «Ver todas» muestra varias filas. Con clic derecho en una calle la marcás como favorita.
  - A la izquierda quedan los ajustes que más se usan. «Todos los ajustes» muestra el resto.
  - «Propiedades» muestra u oculta el panel de la derecha.
- **El sentido de las calles a la vista.** Hay flechas en cada carril mientras dibujás una calle, en las que tenés seleccionadas y en las que están cerca del cursor. Azul es doble mano y naranja es una mano. Se saca con «Ver el sentido de las calles».

### Arreglado
- El botón para cambiar el sentido y el reemplazo de calles leían al revés el sentido de las calles puestas en espejo.

## 0.7.9 - 2026-12-25

### Nuevo
- **Una barrera larga**: en «Paso a nivel» hay un tipo nuevo, con un solo brazo que cruza toda la calle en vez de dos que se juntan en el medio.
- **Barreras también a la salida de las calles de una mano**, para que el paso quede cerrado de los dos lados. Se saca con la casilla «De los dos lados».

### Arreglado
- **Las barreras se pueden poner cerca de un cruce.** Antes el editor no dejaba. Ahora el paso a nivel llega justo hasta el cruce y la barrera se acomoda. Si la vía pisa el borde del cruce, el editor achica esas esquinas para hacerle lugar.
- **La entrada de los túneles.** En muchas calles colgaba una pared de tierra que tapaba la entrada, porque el editor no reconocía toda la calle. Ahora queda abierta de lado a lado. Los túneles que ya tenés se arreglan solos al abrir el mapa.
- Entre dos vías pegadas ya no se ve asfalto roto: el piso del paso a nivel va de una a la otra.
- Al cruce de una vía muy cerca de una esquina, la calle ahora sube hasta los rieles si hay lugar.

### A tener en cuenta
- Para cambiar las barreras que ya pusiste, elegí el tipo y hacé clic de nuevo encima de cada una.
- Si la vía pasa por el medio del cruce, el paso a nivel sigue sin poderse hacer.

## 0.7.8 - 2026-12-25

### Arreglado
- **Edificios de una zona, desde una carpeta tuya**: si elegías una carpeta de tu OMSI 2 original y en openOMSI había otra con el mismo nombre, el editor leía la de openOMSI. Ahora usa exactamente la que elegís, y la ventana muestra la ruta completa.
- Al volver a tocar «Una carpeta de mis objetos…», se abre en la carpeta que habías elegido.
- También podés elegir la carpeta Sceneryobjects entera de OMSI 2.
- Si elegís una carpeta que el editor no puede usar, el aviso te dice dentro de cuál tiene que estar.

## 0.7.7 - 2026-12-25

### Nuevo
- **Reemplazar una calle por otra con un clic.** Hay un botón nuevo arriba, **«Reemplazar calles»** (también con Shift+C o en el panel de Carreteras). Elegís la calle nueva en el catálogo y hacés clic en las que querés cambiar.
  - **Clic**: cambia la calle de cruce a cruce. **Shift + clic**: toda la avenida, pasando los cruces. En el panel también podés elegir que cambie solo el tramo donde hacés clic.
  - **Ctrl + clic** en una calle del mapa la toma como la nueva, sin buscarla en el catálogo.
  - Antes de hacer clic se ve en azul lo que va a cambiar, y abajo el ancho de antes y el de después.
  - Se mantienen el recorrido, las alturas, los puentes y túneles y el sentido de las calles de una mano. Lo que está en la vereda se corre con el cordón, y los cruces se rehacen con el ancho nuevo. Se deshace en un solo paso.
- **Edificios de una zona, sacados de una carpeta tuya.** En «Edificios de una zona» elegís **«Una carpeta de mis objetos…»** y todos los edificios salen de esa carpeta de Sceneryobjects (y de las que tenga adentro), sin mezclar con otros.
  - Para cada edificio busca el objeto que mejor va en ancho, fondo y altura, lo pone con el frente a la calle, pegado al de al lado, y trata de no repetir el mismo.
  - Lo que no es un edificio (bancos, árboles, carteles, partes de calle) no lo usa.
  - El programa se acuerda de la carpeta.

### Arreglado
- Al cambiar el tipo o los carriles de un solo tramo de calle, a veces una de las puntas quedaba sin la transición de ancho.

### A tener en cuenta
- Los objetos de OMSI no se pueden estirar: si en la carpeta no hay nada de la medida de un edificio, ese lugar queda vacío y la ventana te dice cuántos fueron.
- El frente de cada objeto se reconoce solo, por las puertas y ventanas. En la prueba acertó 85 de 90. Si los tuyos salen de espaldas, en la misma ventana se elige el lado.
- Una calle con estaciones de Metrobus no se reemplaza hasta que saques las estaciones, y las dársenas quedan como estaban.

## 0.7.6 - 2026-12-25

### Nuevo
- **54 frentes más, casi todos de negocios, talleres, galpones y fábricas**. Ahora hay **453**, y 394 salen de fotos reales de Buenos Aires.
  - **37 negocios**: gomerías, repuestos, pinturerías, kiosco, verdulería, panadería, fábrica de pastas, cerrajería, bar, peluquería y locales con persiana, de una y dos plantas.
  - **15 galpones y fábricas**: la fábrica de ladrillo de Haedo, la del techo en serrucho y el portón a rayas de Caseros, un depósito de Sáenz Peña, talleres de Devoto y José Ingenieros, un galpón de chapa y depósitos con portones.
  - Una planta baja y un piso de departamentos.
- **Los nuevos aparecen más seguido** en los negocios y galpones, para que las avenidas y las zonas de fábricas se repitan menos.
- **También en los que ya pusiste**: al abrir el mapa, los edificios del editor toman solos los frentes nuevos. Quedan en el mismo lugar y no tenés que hacer nada. Los que tienen una foto tuya no se tocan.

### A tener en cuenta
- Los portones de garaje vuelven a cambiar de lugar. Si ya habías puesto entradas de garaje, algunas van a quedar corridas.
- El programa pesa unos 3 MB más, y los edificios usan siete texturas en lugar de seis.
- Tapé marcas, teléfonos y carteles de venta, y saqué autos y gente, así que en algunos frentes se nota un retoque de cerca. En cinco frentes la persiana estaba tapada por un grafiti o un árbol y puse la de otra foto. En algunos quedaron cables o ramas.
- Las fotos nuevas son de Bastian Greshake Tzovaras (Panoramax Argentina, CC BY-SA 4.0) y de Just a Man (Wikimedia Commons, CC BY 4.0). Los créditos están en `barrio_autores.txt`, junto a las texturas: si compartís el mapa, dejá ese archivo.

## 0.7.5 - 2026-12-25

### Nuevo
- **Casi el doble de frentes**: había 208 y ahora hay **399**.
  - **191 son frentes reales nuevos**, sacados de fotos de Luján y San Isidro. En total hay 340 de fotos y los 59 repintados de antes.
  - Son 112 casas de una y dos plantas, 14 negocios, 10 fábricas y galpones, y 55 plantas bajas y pisos de departamentos.
- **Los edificios de departamentos cambiaron mucho**: antes había muy pocos modelos. Ahora tienen balcones, ladrillo a la vista, cocheras y halls de entrada de edificios de verdad, y muchas veces la planta baja y los pisos son del mismo edificio.
- **También en los que ya pusiste**: al abrir el mapa, los edificios del editor toman solos los frentes nuevos. Quedan en el mismo lugar y no tenés que hacer nada. Los que tienen una foto tuya no se tocan.

### Arreglos
- En los edificios de tres o cuatro pisos, los pisos de arriba salían demasiado altos. Ahora tienen una altura normal.

### A tener en cuenta
- Los portones de garaje vuelven a cambiar de lugar. Si ya habías puesto entradas de garaje, algunas van a quedar corridas.
- El programa pesa unos 6 MB más, y las casas usan seis texturas en lugar de cuatro.
- Les saqué autos, gente, postes y marcas, así que en algunos frentes se nota un retoque de cerca. En algunos quedaron cables o ramas.
- Las fotos nuevas son de Bastian Greshake Tzovaras (Panoramax Argentina, licencia CC BY-SA 4.0). Los créditos están en `barrio_autores.txt`, junto a las texturas: si compartís el mapa, dejá ese archivo.

## 0.7.4 - 2026-12-25

### Nuevo
- **Más de 200 frentes de edificios**: había 35 y ahora hay **208**.
  - **149 salen de fotos reales** de casas, negocios, galpones y departamentos. Los nuevos son de La Plata, Luján y Boulogne, fotografiados desde la calle.
  - Los otros **59 son esos mismos frentes con la pared pintada de otro color**.
  - Hay casas con teja, casonas viejas, chalets, dúplex, cocheras, monoblocks, ferretería, gomería, pollajería, verdulería, kioscos, panadería, locales con persiana y galpones.
- **También en los que ya pusiste**: al abrir el mapa, los edificios del editor toman solos los frentes nuevos. Quedan en el mismo lugar y no tenés que hacer nada. Los que tienen una foto tuya no se tocan.
- Los negocios de dos pisos ahora pueden ser una sola foto entera, con su planta alta de verdad.

### A tener en cuenta
- En un mapa con miles de casas los frentes se siguen repitiendo, pero mucho menos que antes.
- Los portones de garaje vuelven a cambiar de lugar. Si ya habías puesto entradas de garaje, algunas van a quedar corridas.
- El programa pesa unos 6 MB más, y las casas usan cuatro texturas en lugar de dos.
- Les saqué autos, gente, postes y marcas, así que en algunos frentes se nota un retoque de cerca.
- Las fotos nuevas son de Bastian Greshake Tzovaras (Panoramax Argentina, licencia CC BY-SA 4.0). Los créditos están en `barrio_autores.txt`, junto a las texturas: si compartís el mapa, dejá ese archivo.

## 0.7.3 - 2026-12-24

### Nuevo
- **Frentes de verdad**: las casas, negocios, fábricas y edificios que hace el editor ahora llevan fotos reales de Buenos Aires, en lugar de los frentes dibujados.
  - Son **30 frentes**: 13 casas, 7 negocios, 4 fábricas y galpones, y el resto pisos altos, departamentos y oficinas. Hay de Morón, Ciudadela, Castelar, Laferrere, Caseros, Versalles, Villa Real y otros lugares. Además, 5 están repetidos con otro color de pared.
  - Cada edificio elige solo el que le va según su ancho y sus pisos. No quedan dos iguales pegados.
  - De noche se prenden las ventanas y las vidrieras.
  - Las medianeras son de ladrillo, revoque o chapa, con alguna ventana al fondo.
- **También en los que ya pusiste**: al abrir el mapa, los edificios del editor cambian solos sus frentes viejos por los nuevos. Quedan en el mismo lugar y no tenés que hacer nada.
  - La primera vez puede tardar un rato. Podés seguir trabajando, y un aviso te dice cuándo terminó.
  - Los edificios a los que les pusiste una foto tuya no se tocan.

### Mejorado
- Los galpones y fábricas grandes que figuraban con 3 m de alto ahora tienen entre 5 y 7 m.
- Cuando cambian muchos archivos de golpe, el editor los vuelve a leer más rápido.

### A tener en cuenta
- En un mapa con miles de casas, los mismos frentes vuelven a aparecer cada tanto.
- Los portones de garaje cambian de lugar con los frentes nuevos. Si ya habías puesto entradas de garaje, algunas van a quedar corridas.
- Las fotos son de Wikimedia Commons, con licencia libre. Los autores están en `barrio_autores.txt`, junto a las texturas: si compartís el mapa, dejá ese archivo.

## 0.7.2 - 2026-12-24

### Nuevo
- **Edificios pegados a la calle** (Edificios de una zona): con la casilla **Pegados a la calle**, cada edificio se endereza con su calle, su frente va sobre la línea de la vereda y los vecinos quedan pared con pared. Viene marcada; si la sacás, aparecen como antes.
  - **hasta 12 m**: el que está más lejos de la calle que eso se queda en su lugar, como una escuela o una fábrica en su terreno. Podés cambiar la distancia.
  - El que está detrás de otro solo se endereza.
- **Pegar a la calle los que ya están**: un botón en la misma ventana para los edificios que ya pusiste. Marcás la zona y lo apretás.
  - Mueve solo los edificios que hizo el editor. No agrega ni saca ninguno, y los demás objetos no se tocan.
  - Si ya tenían entradas de garaje, las vuelve a poner frente a cada portón.
  - Se deshace en un solo paso.

### Mejorado
- **El panel de Carreteras se desplaza**: las opciones tienen su propia barra, y la lista de tipos de calle queda siempre a la vista debajo.
  - Arrastrá la línea que las separa para darle más lugar a una o a otra. Con doble clic vuelve a como estaba.
  - El panel de Objetos funciona igual.

### A tener en cuenta
- En esquinas muy cerradas, donde no entran todos, algunos edificios se quedan donde estaban.

## 0.7.1 - 2026-12-24

### Nuevo
- **Todas las líneas de Buenos Aires** (Mapa > Tracks GPS para calcar > **Todas las líneas de Buenos Aires…**): la lista completa de Capital y Gran Buenos Aires que tiene OpenStreetMap.
  - Buscás por **número, empresa o lugar**: `236`, `257 580 582`, `Morón`. Da igual si ponés los acentos o no.
  - Las que pasan por tu mapa llevan una marca verde, y con una casilla ves **solo esas**.
  - Elegís líneas enteras, o abrís una y elegís ramal por ramal, ida o vuelta. También podés elegir todas las de la lista.
  - Los recorridos elegidos aparecen en la lista de tracks, para calcarlos, compararlos con tus calles o construirlos como siempre. Hasta 300 por vez.
- **Lista de tracks con muchos recorridos**: ahora se desplaza, y tiene botones para mostrar, ocultar o quitar todos. Con más de seis, hacé clic en el nombre de uno para ver sus botones.

### Mejorado
- Una calle por la que pasan varias líneas se dibuja una sola vez, y lo que está muy lejos no se dibuja: así muchos recorridos juntos pesan menos.

### A tener en cuenta
- La primera vez, la lista puede tardar un minuto o dos. Después queda guardada una semana.
- Los números municipales (del 500 en adelante) se repiten entre partidos: por eso podés ver más de una 501.
- Si una línea o un ramal no está cargado en OpenStreetMap, no aparece.

## 0.7.0 - 2026-12-24

### Corregido
- **Los paradores salían blancos.** Los colores de andenes, refugios, postes de parada y postes de luz (amarillo, ámbar, gris oscuro, marrón) no se veían: ahora están dentro de las texturas y se ven bien.
- **El nombre de la parada** salía en letra clara y fina. Ahora va en el color que corresponde y con trazo más grueso.
- **Lo que ya tenés puesto se arregla solo** al abrir el programa, sin mover ni rehacer nada.

### Mejorado
- **Buscar líneas de colectivo** (Mapa > Tracks GPS para calcar > Línea):
  - Podés buscar varias juntas: `257 580 582`, o con comas.
  - Si una línea **no pasa por tu mapa**, te dice a cuántos kilómetros pasa y muestra sus recorridos, en vez de no encontrar nada. Con un botón los podés traer igual.
- **Traer calles de OpenStreetMap**: en **Solo las líneas** también podés separar los números con espacios, y avisa cuáles no pasan por el mapa.

### A tener en cuenta
- Si ya pasaste el mapa a otra computadora o lo subiste, copiá de nuevo las carpetas `Stops` y `Poles` de `Sceneryobjects\openMapper` después de abrir esta versión.

## 0.6.9 - 2026-12-24

### Nuevo
- **Cambiar el sentido de las calles con un botón por tramo.** Herramienta Calles > **Sentido de las calles**: cada tramo, de cruce a cruce, muestra un botón con la flecha del sentido de los autos. Un clic lo va cambiando: **mano única, al revés, doble mano**.
  - Azul es doble mano y naranja es mano única, hacia donde apunta la flecha.
  - Los cruces de las puntas **se rehacen solos**, con los giros que corresponden al sentido nuevo.
  - Con **Seguir a través de los cruces** cambia la avenida entera mientras sea la misma calle.
- También está en el panel de una calle seleccionada, debajo de Carriles: **Al revés** y **Doble mano**.
- La calle conserva el ancho, los carriles, las veredas y las filas de objetos.

### A tener en cuenta
- Las líneas ya pintadas en el asfalto no cambian: si la calle tiene doble línea amarilla en el medio, la sigue teniendo.
- Si un recorrido de colectivo ya armado pasaba en contra del sentido nuevo, hay que rehacer ese tramo del recorrido.
- En una calle con corredor de Metrobus, primero hay que sacar el corredor.

## 0.6.8 - 2026-12-24

### Nuevo
- **Postes de luz y postes con cables a lo largo de las calles**, con un clic. Herramienta Calles > **Postes de luz y de cables**: elegís el modelo, hacés clic de un lado de la calle y pone la fila pareja de cruce a cruce.
  - **Cinco modelos propios**: luminaria con brazo, luminaria con dos brazos (para bulevares), farol, poste de madera con cables y poste de hormigón con cables.
  - Los cables **cuelgan solos de poste a poste**, cruzan la esquina y **siguen al poste** cuando lo movés. Si borrás uno, se unen los vecinos.
  - Pueden ir del lado donde hacés clic, de los dos lados, alternados o en el medio.
  - Se elige la altura, la distancia entre postes, la distancia al cordón, el largo del brazo y la luz: **blanca (LED) o naranja (sodio)**. De noche iluminan la calle.
  - Los postes de cables pueden llevar luminaria y un transformador.
  - Con **Seguir a través de los cruces** hace toda la avenida de una sola vez.
  - Con **Sacarlos**, un clic quita los de ese tramo. Poner otra fila en el mismo lugar reemplaza la anterior.
  - Con dos o más postes de cables seleccionados aparece el botón **Colgar cables entre los postes seleccionados**.
- Esquivan bocacalles y paradas de colectivo de openMapper, y no se ponen dentro de los túneles. Los postes de cables tampoco van sobre los puentes.

### A tener en cuenta
- Cada fila se deshace en un solo paso.

## 0.6.7 - 2026-12-24

### Nuevo
- **Vista bajo tierra**, para editar túneles y bajos niveles. Se activa con **Shift+U**, desde el menú **Ver** o en las opciones de la herramienta Calles.
  - El suelo y las calles de arriba quedan como un velo, y los túneles se ven **sin el techo**, sobre fondo oscuro.
  - Los clics pasan de largo lo de arriba: podés seleccionar, mover y seguir dibujando la calle de abajo como si estuviera en la superficie.
  - El corte sigue solo al túnel más cercano al centro de la vista, o a la calle que tengas seleccionada. Si estás dibujando bajo tierra (con Re Pág / Av Pág), sigue a esa profundidad.
  - También podés elegir a mano a qué profundidad cortar.

### A tener en cuenta
- Mientras está activa, lo que quedó por encima del corte no se puede seleccionar: apagala con Shift+U para volver a la vista normal.
- Es solo una ayuda del editor: no cambia nada del mapa.

## 0.6.6 - 2026-12-24

### Nuevo
- **Cuatro modelos de parador como los reales**, hechos a partir de fotos. Están primeros en la lista **Modelo**, tanto en la parada de colectivo como en el corredor de Metrobus:
  - **Tipo Juan B. Justo**: pórticos oscuros que se curvan atrás, techo ámbar, franja con el nombre, vidrio con dibujo, asientos individuales y baranda.
  - **Tipo Juan B. Justo, cerrado**: lo mismo, con columnas inclinadas al frente, planchuelas onduladas, puertas y molinetes.
  - **Tipo Gaona (Morón)**: con malla metálica negra atrás.
  - **Tipo 9 de Julio**: techo y fondo de vidrio verde.
- Todos llevan el borde de goma amarilla del lado de los colectivos y miden lo mismo que antes: no le sacan carriles a la avenida.
- **El poste con el dibujo del bus se puede sacar** con una casilla, en cualquier modelo de andén y en el refugio. Los cuatro modelos nuevos vienen sin el poste, como los reales. Si cada colectivo tiene su lugar (A, B, C), la letra pasa a una placa en la columna.
- Color nuevo: **Ámbar**.

### A tener en cuenta
- Son modelos propios inspirados en los reales, sin logos ni marcas.
- Los paradores que ya pusiste quedan como están: para cambiarlos, sacalos y ponelos de nuevo.

## 0.6.5 - 2026-12-24

### Mejorado
- **Texturas nuevas, al doble de resolución o más**, en todo lo que arma el editor:
  - **Puentes**: hormigón con las marcas del encofrado, manchas y poros; vigas de acero con remaches en relieve, pintura gastada y óxido en las uniones; ladrillos cada uno de su tono, con la junta hundida; barandas con forma de caño.
  - **Túneles**: azulejos con brillo y bisel, franja azul, chorreaduras y hollín; techo de hormigón ahumado.
  - **Semáforos**: carcasas con desgaste y polvo, columnas de acero galvanizado y lentes con más definición.
  - **Pasos a nivel**: losas con estrías antideslizantes, marco de acero, riel pulido, y barreras y carteles con lámina reflectante gastada.
- **Lo que ya tenías hecho se actualiza solo** al abrir el programa: no hay que rehacer puentes, túneles, semáforos ni cruces.
- Si a alguna de esas texturas la editaste vos, queda como la dejaste.

### A tener en cuenta
- Si ya pasaste el mapa a otra computadora o lo subiste, copiá de nuevo las carpetas `texture` de `Splines\openMapper` y `Sceneryobjects\openMapper`.

## 0.6.4 - 2026-12-24

### Nuevo
- **Metrobus por el medio de la avenida.** Seleccioná la calle y tocá "Metrobus por el medio".
  - Queda un carril solo para colectivos por mano, con cordón que los separa de los autos y "SOLO BUS" pintado.
  - Si hay boulevard, ocupa su lugar. Si no, usa el carril de adentro que ya existe: una avenida de 3 y 3 queda con 2 y 2 para autos y 1 y 1 para Metrobus. **Las veredas no se mueven.**
  - Va de cruce a cruce o a lo largo de toda la avenida. Con otro botón se quita y la calle vuelve a ser la de antes.
- **En los cruces** los colectivos siguen derecho por su carril, los autos no pueden doblar cruzando el corredor y el Metrobus tiene su propio semáforo, que cambia junto con el de la avenida. Los giros se pueden habilitar a mano en los carriles de cada cruce.
- **Estaciones con un clic** (herramienta de calles, "Estación de Metrobus"):
  - **En la esquina, una de cada lado del cruce**, como en la avenida San Martín: antes o después del cruce, con la senda peatonal para llegar.
  - **Los andenes son finos (2 m) y no sacan ningún carril**: los del Metrobus se corren apenas para el otro lado y entran todos.
  - Un solo parador, dos enfrentados, o uno en el medio para colectivos con puerta a la izquierda.
  - De 1 a 4 colectivos, con paradas A, B, C, y un segundo carril para pasar si querés.
- **Cinco modelos de parador**: techo recto, techo curvo, paraguas, módulos separados y estación cerrada de vidrio, en cinco colores. Sirven también para las paradas del costado.
- **Parada del costado en el carril de afuera**: ese carril termina en el parador y la vereda queda entera.

### Cambios
- Los textos nuevos del editor salen en español e inglés. Los demás idiomas conservan lo que ya tenían traducido.

### A tener en cuenta
- Una avenida de dos carriles por mano sin boulevard queda con uno para autos. Si preferís que conserve los dos y se ensanche, apagá "Achicar la calle y dejar las veredas" antes de tocar el botón. Con un boulevard de unos 6 m quedan los dos.
- Lo que estaba plantado en el boulevard se saca. Con deshacer vuelve.
- El semáforo del Metrobus no tiene una fase propia: abre junto con el de los autos que siguen derecho.

## 0.6.3 - 2026-12-24

### Nuevo
- **Paradas propias al costado de la calle.** En la herramienta de calles, tildá "Parada al costado de la calle" y hacé clic del lado donde va. Hay tres:
  - Poste con cartel.
  - Refugio con techo, banco, vidrios y plano.
  - **Parador de Metrobus**: andén elevado con rampas, techo largo, bancos, barandas, franja amarilla, luces y tótem.
- El nombre que escribís aparece en el techo y en el cartel. La parada ya queda lista para el horario, con lugares donde espera la gente, parada y sentada.
- El parador puede ser de 1 a 4 colectivos, y cada lugar puede ser una parada aparte (A, B, C) para repartir las líneas.
- Podés ponerla **sobre el carril** o **en una dársena**, que se corta sola en la vereda para que los demás pasen. También una de cada lado con un solo clic.
- Cinco colores: amarillo, azul, rojo, verde y blanco. Se adapta a curvas y pendientes.
- **Paradas desde OpenStreetMap con estos modelos**: poste o refugio según lo que diga el mapa, o todas iguales.
  - "Solo las líneas": escribí 236 y trae solamente las paradas y los recorridos de esa línea.
  - "Solo las paradas": las pone en un mapa que ya tiene las calles hechas, sin construir nada más.

### Mejorado
- **Pasos a nivel**: la vereda, el cordón y el boulevard bajan y quedan a la misma altura que la calle y las losas. Los que ya tenías hechos se arreglan con un clic encima con la misma herramienta.

### A tener en cuenta
- Las paradas de una línea salen solo si alguien cargó ese recorrido con sus paradas en OpenStreetMap.
- Si después movés la calle, borrá la parada y volvé a ponerla.

## 0.6.2 - 2026-12-24

### Nuevo
- **Pasos a nivel con barreras, luces y campana.** En la herramienta de calles, tildá "Paso a nivel" y hacé clic donde se cruzan una calle y una vía.
  - La calle sube sola hasta los rieles, se ponen losas entre ellos y se pintan las líneas de detención.
  - Cuando viene un tren titilan las luces, suena la campana, bajan las barreras y los autos esperan. Se abre cuando terminó de pasar.
  - Hay cuatro tipos: media barrera, barrera completa, solo luces y campana, o solo la cruz.
  - Sirve con vía simple o doble, en diagonal y en curva.
  - Podés elegir desde cuántos metros avisa el tren y cuántos segundos titilan las luces antes de que baje la barrera.
- "Ponerlos en todo el mapa" hace uno en cada lugar donde una calle y una vía se cruzan a nivel del suelo.
- Otro clic sobre uno hecho lo rehace con lo que elegiste. Con Supr se quita, y la calle y la vía vuelven a quedar enteras.

### A tener en cuenta
- Hace falta que pasen trenes por esa vía (con horario o manejados por vos): sin trenes queda siempre abierto.
- Si después movés la calle o la vía, quitá el paso a nivel antes y volvé a ponerlo.
- No se puede donde la vía corta la calle a menos de 30 grados, ni pegado a un cruce.

## 0.6.1 - 2026-12-24

### Nuevo
- **Los puentes y túneles de OpenStreetMap se arman solos.** Al traer las calles, lo que ahí figura como puente pasa por arriba y lo que figura como túnel, por abajo, con sus rampas, columnas, muros y luces.
  - Un puente sobre un arroyo queda a nivel, con el terreno rebajado debajo.
  - Una calle que pasa por abajo de un puente ferroviario corto baja en un bajo nivel y la vía no se mueve. Bajo un viaducto largo la calle no se toca.
  - Las calles que se juntan en una rampa llegan todas a la misma altura.
  - Se puede apagar en la ventana de OpenStreetMap con "Puentes y túneles".
- El generador de mapas ahora también les pone puente, muros o túnel a las calles que ya subía o bajaba.
- **Tres estilos más de puente:** cajón de hormigón con pasamanos, reticulado de acero y ladrillo.
- Los cruces unidos que quedan en altura tienen baranda en todo el borde y están cerrados por abajo.

### Arreglado
- Los cruces en altura dejaban ver el cielo por debajo de las veredas.

### A tener en cuenta
- Las alturas son calculadas (6,8 m sobre una calle, 7,6 m sobre una vía), porque OpenStreetMap no trae la medida real.
- Un viaducto ferroviario largo sigue quedando en el suelo.

## 0.6.0 - 2026-12-23

### Nuevo
- **Bajo nivel y túneles.** Con la herramienta de calles, Av Pág baja el final de la calle por debajo del suelo, con las mismas rampas que los puentes.
  - Hasta 6,4 m de profundidad la calle va entre muros, a cielo abierto y con barandas arriba. Más abajo es un túnel, con bocas, azulejos y luces. Podés cambiar esa profundidad.
  - El terreno se abre solo donde la calle va entre muros. Arriba del túnel queda como estaba, para poner calles y edificios.
  - Donde otra calle o una vía pasa por arriba del bajo nivel, se le arma sola la losa con barandas.
  - Mientras dibujás ves la profundidad, la pendiente y la altura libre bajo lo que pasa por arriba, en rojo si no entra un colectivo.
- También sirve con una calle que ya está hecha: en "Altura y puente" poné un número menor que 0 y tocá "Llevar este tramo a esa altura".

### Arreglado
- Al mover o doblar un puente, el terreno subía con él y lo tapaba por debajo.
- Al seguir dibujando desde la punta de un puente recién hecho, la calle podía arrancar desde un corte del medio.

### A tener en cuenta
- Un cruce adentro de un bajo nivel o de un túnel todavía no se arma con muros: conviene hacerlo a nivel del suelo.
- Si después cambiás la altura del terreno al lado de los muros, tocá "Rehacer las columnas" y los muros se acomodan.

## 0.5.9 - 2026-12-23

### Arreglado
- **Las actualizaciones ahora se instalan solas.** Antes el programa buscaba una sola vez, al abrirlo, y si fallaba no avisaba nada.
  - Busca al abrir y cada media hora mientras esté abierto. Si falla, vuelve a probar a los 5 minutos.
  - Baja la versión nueva mientras trabajás y te muestra el porcentaje abajo a la derecha. No te corta lo que estás haciendo: se usa la próxima vez que abras el programa, o al tocar "Reiniciar ahora".
  - Si GitHub no contesta por demasiadas consultas, la busca por otro camino.
  - Funciona aunque el antivirus revise las conexiones.
  - Las descargas lentas ya no se cortan a los 5 minutos.
- En Ayuda, "Actualizaciones…", podés elegir que se instale sola, que te la ofrezca o que no busque nunca.

### A tener en cuenta
- Esta versión hay que bajarla a mano una vez. Desde acá se actualiza sola.
- Si alguna vez tocaste "No ofrecer más actualizaciones", eso queda guardado: cambialo en esa ventana.

## 0.5.8 - 2026-12-23

### Nuevo
- **Calles en altura y puentes.** Con la herramienta de calles, Re Pág y Av Pág suben o bajan el final de la calle que estás dibujando, en pasos de 1, 2,5, 5 o 10 m.
  - Hasta 3 m se arma un terraplén; más arriba, un puente. Podés cambiar esa altura o forzar una de las dos cosas.
  - Hay tres tipos de puente: vigas de hormigón, losa fina con barandas y vigas de acero.
  - Las columnas y los estribos se ponen solos. Las columnas esquivan las calles y las vías de abajo, y se acomodan si movés el puente o si después dibujás una calle por debajo.
  - Mientras dibujás ves la altura, la pendiente máxima y el espacio libre sobre la calle de abajo. Se ponen en rojo si la rampa es muy empinada o si no pasa un colectivo.
  - Una calle que pasa por arriba de otra no arma cruce.
- **Subir una calle que ya está hecha.** Seleccionala y abrí "Altura y puente": elegís la altura y "Subir este tramo" hace las rampas de los dos lados. "Volver al suelo" la baja.
- **"Ponerle puente" y "Quitar el puente"** en los tramos seleccionados, sin cambiarles la altura.

### A tener en cuenta
- El tablero es parte de la calle: si la movés, la doblás o le agregás carriles, el puente la sigue.
- Un cruce arriba de un puente se arma con barandas y tablero. En los de varios puntos (calles que entran muy juntas) todavía falta la parte de abajo.
- Los terraplenes no tapan las calles de al lado, pero tampoco tienen muro de contención.

## 0.5.7 - 2026-12-23

### Mejorado
- **Una calle nueva entra al cruce donde vos apuntás, no siempre al centro.** Tanto si la empezás en un cruce como si la terminás ahí.
  - Al pasar el mouse por un cruce ves un aro blanco en el centro y un punto naranja donde se va a unir la calle. Dentro del aro va al centro; fuera, al lugar que marcás.
- **Giros más suaves en los cruces de varios puntos.** Los autos ya no hacen quiebres cuando dos calles entran muy cerca una de otra. Los giros imposibles, por ser demasiado cerrados, se sacan si el carril tiene otra salida.
- **El paso de una calle angosta a una ancha es suave:** el cordón va en curva y las líneas pintadas siguen de un lado al otro.

### Nuevo
- **Agregar o quitar carriles solo en un tramo, con transición.** En "Carriles" elegí "Solo el tramo seleccionado, con transición suave" y el largo, de 10 a 80 m. Con el cuchillo (K) cortás la calle justo donde querés que empiece.

### A tener en cuenta
- Un cruce con semáforos los pierde si le entra una calle fuera del centro. El editor te avisa cuando pasa; con Ctrl+Z vuelve como estaba.

## 0.5.6 - 2026-12-23

### Nuevo
- **Onda verde.** Seleccioná una avenida y abrí "Onda verde" en sus propiedades: elegís la velocidad y el sentido, y coordina los semáforos de todos los cruces que siguen derecho.
  - Los cruces quedan con el mismo ciclo y cada uno arranca más tarde según lo que se tarda en llegar.
  - Puede ser de ida, de vuelta o en los dos sentidos. Al terminar te dice cuántos segundos de verde corrido quedaron para cada lado.
- **Recorrido de una línea contra las calles del mapa.** En "Tracks GPS para calcar":
  - Escribís el número de línea, por ejemplo 236, y "Buscar su recorrido" lo trae de OpenStreetMap, de ida y de vuelta. También sirve un archivo GPX, KML o GeoJSON.
  - "Comparar con las calles del mapa" pinta el recorrido: verde donde el colectivo pasa, rojo donde falta la calle y naranja donde va a contramano. Una cruz rosa marca dónde los carriles no se unen.
  - Te da los metros de cada cosa y una lista para ir a cada lugar con un clic.
  - "Construir las calles que faltan" las hace todas con el tipo de calle elegido, en un solo paso para deshacer.

### A tener en cuenta
- Para buscar o comparar un recorrido, el mapa tiene que tener su lugar real puesto (Mapa, Lugar real).
- En los dos sentidos la onda verde es un arreglo: siempre queda menos verde corrido que en un solo sentido.
- La coordinación cuenta con que todos los semáforos empiecen a contar a la misma hora del juego. Falta comprobarlo dentro de OMSI.
- Si después cambiás los tiempos de un cruce, volvé a coordinar la avenida.

## 0.5.5 - 2026-12-23

### Nuevo
- **Lomos de burro y badenes.** Clic derecho sobre la calle, "Lomo de burro o badén acá". Hay tres:
  - **Lomo de burro**, con las franjas amarillas.
  - **Senda peatonal elevada**, plana arriba y con la senda pintada.
  - **Badén**, un tramo hundido de cemento.
  - Sube o baja la calzada misma, no es un dibujo, y los recorridos del tráfico siguen el relieve. La altura va de 3 a 12 cm y se cambia en sus propiedades. Desde ahí también se saca y la calle se vuelve a unir.
- **Calle sin salida.** Clic derecho sobre la calle, "Calle sin salida": el final más cercano se cierra con cordón y vereda, o termina en una rotondita donde el tráfico da la vuelta.
  - El radio de la rotondita se cambia en sus propiedades, de 5 a 20 m. Para un colectivo largo hacen falta unos 13 m.

### A tener en cuenta
- Lo que se siente al pasar por un lomo o un badén depende de OMSI y de la suspensión de cada colectivo. Probalo en el juego y ajustá la altura.
- Cada lomo o badén ocupa 6 m de calle y no entra pegado a un cruce.
- Si después dibujás una calle que cruza el final cerrado, se abre y queda un cruce común.

## 0.5.4 - 2026-12-23

### Nuevo
- **Ochavas.** La vereda corta la esquina en diagonal, como en las ciudades de acá, y el cordón sigue redondeado.
  - Se activan en cada cruce, en sus propiedades, con la medida que quieras (5 m para empezar).
  - "Las mismas esquinas en todos los cruces del mapa" las pone de una vez en los que ya tenías.
  - En el panel de carreteras, "Ochavas en las esquinas" hace que los cruces nuevos ya salgan así. Viene desactivado.
- **Entradas de garaje:** una rampa sobre el cordón y una franja de cemento en la vereda.
  - Clic derecho sobre la calle, del lado del garaje: "Entrada de garaje acá".
  - En la ventana de edificios de una zona, "Entradas de garaje frente a los portones" las pone frente a cada portón de los edificios que hizo el editor. No repite las que ya están.
  - También clic derecho sobre un edificio: "Entrada de garaje frente a su portón".

### A tener en cuenta
- Los edificios de esquina no se recortan con la ochava: si uno la tapa, hay que moverlo.
- La entrada de garaje es un objeto apoyado sobre el cordón. Si después movés o ensanchás la calle, fijate que siga en su lugar.

## 0.5.3 - 2026-12-23

### Nuevo
- **Agregar y quitar carriles con un botón.** Seleccioná una calle y usá "+1" o "−1" de cada lado, a la izquierda o a la derecha. Una calle de ida y vuelta pasa a avenida de dos carriles por mano. También está en el clic derecho, "Carriles".
  - Funciona con cualquier tipo de calle: las de OMSI, las de addons y las tuyas, con boulevard o sin él.
  - El cordón, la vereda y lo que hay sobre ella (postes, paradas, árboles) se corren con el nuevo ancho.
  - Los cruces de las puntas se rehacen solos y conservan semáforos, sendas y demás opciones.
  - Si la calle tiene líneas pintadas, aparece la línea cortada entre los dos carriles.
- **"Seguir pasando los cruces, mientras la calle sea la misma"** cambia toda la avenida de una vez. Sin marcar, solo cambia hasta el próximo cruce para cada lado.
- Si quitás los carriles que agregaste, la calle vuelve a ser la original. Cada cambio se deshace en un paso.

### A tener en cuenta
- Los edificios no se corren: si una vereda ensanchada llega a una casa, hay que moverla a mano.
- Derecha e izquierda son las del sentido en que se dibujó la calle.
- En cada mano queda siempre al menos un carril.

## 0.5.2 - 2026-12-23

### Nuevo
- **Semáforos con modelo propio**, hechos para reemplazar a los chicos de OMSI: columna con brazo sobre la avenida, columna simple junto al cordón, flecha para el giro protegido y semáforo peatonal con las figuras.
- **Se eligen en cada cruce.** Con los semáforos activados, en las propiedades del cruce aparecen:
  - **Modelo:** según la calle (brazo si entran dos carriles o más, columna si entra uno), siempre con brazo, siempre columna, los de OMSI o un objeto tuyo.
  - **Color:** negro, amarillo o gris, con o sin placa negra de borde blanco detrás.
  - **Repetir el semáforo del otro lado del cruce.**
- **"Usar este en todos los cruces del mapa"** cambia de una vez los que ya tenías. Se deshace en un paso.
- Los cruces nuevos toman el último modelo que elegiste.

### Arreglado
- Los semáforos quedaban girados al revés, de espaldas al que llega. Ahora miran al tránsito, también los de OMSI. Los cruces ya hechos se corrigen al rehacerlos o al cambiarles el modelo.

### A tener en cuenta
- Los cruces que ya tenían semáforos conservan los de OMSI hasta que les cambies el modelo.
- Para usar un objeto tuyo tiene que ser un semáforo de OMSI (con `[trafficlight]`): elegilo primero en la herramienta Objetos.

## 0.5.1 - 2026-12-23

### Nuevo
- **El boulevard puede seguir entero por el cruce.** Se activa o desactiva en cada cruce, cuando quieras, también en los que ya tenías hechos: seleccioná el cruce y marcá "El boulevard sigue entero por el cruce", o hacelo con clic derecho.
  - Activado, el pasto y el cordón de la avenida pasan de largo y nadie cruza por encima, tampoco el tráfico: desde la calle lateral solo se dobla a la derecha.
  - Si el cruce tiene paso peatonal sobre la avenida, el boulevard le deja el hueco.
  - Funciona también en dos cruces muy juntos que el editor une en uno: el boulevard se ve de corrido.
  - Se conserva al rehacer o mover el cruce, y se deshace en un paso.
- **"Mantener el boulevard en los cruces"**, en el panel de carreteras: los cruces nuevos ya salen con el boulevard entero. Viene desactivado.

### Arreglado
- En los cruces unidos, los giros hacían un quiebre brusco en avenidas anchas. Ahora son curvas.
- En los cruces unidos, dos carriles ya no doblan a la vez hacia una calle de un solo carril: a la derecha dobla el del cordón y a la izquierda el del medio.

### A tener en cuenta
- Si se cruzan dos avenidas con boulevard, sigue una sola y la elegís vos. La opción automática deja las dos cortadas.
- Si del otro lado del cruce la calle no tiene un boulevard igual, el editor avisa y lo deja cortado.
- Agregar un carril de giro a la izquierda en esa avenida vuelve a cortar el boulevard en ese cruce.
- Los cruces unidos que ya tenías toman los giros nuevos cuando los rehacés.

## 0.5.0 - 2026-12-23

### Nuevo
- **Edificios de una zona**, con botón propio en la barra de arriba. Marcás un rectángulo arrastrando sobre el mapa, buscás qué hay en ese lugar de verdad y los creás todos juntos. Se deshace en un solo paso.
  - **No duplica:** se saltea todo lugar donde ya haya un edificio, tuyo o creado antes. Podés repetir la zona o marcar otra que se pise.
  - **Respeta las calles:** si un edificio se mete un poco en la vereda, se recorta hasta la línea de la calle. Si queda en el medio de la calle, no se pone.
  - **Más edificios:** los contornos salen de Overture Maps, que junta OpenStreetMap, Google Open Buildings, Microsoft y Esri.
  - **Alturas:** usa la medida si existe, si no la que estimó Google desde satélite, y si no una habitual para ese tipo de edificio.
  - **Aspecto de barrio:** casas bajas pegadas a la vereda, techo plano, medianeras, portones, rejas, tanque de agua y locales con persiana y cartel. De noche se prenden ventanas y carteles.
  - Antes de crear nada ves cuántos se van a poner, cuántos se descartan y por qué, con el contorno de cada uno sobre el mapa.
- **Fotos en las paredes.** Clic derecho sobre un edificio, "Fotos en sus paredes…": elegís una cara, cargás tu foto y la acomodás ahí mismo, sin otro programa.
  - Arrastrás para moverla y tirás de los bordes o las esquinas para estirarla a lo ancho o a lo alto. Con la rueda la agrandás o la achicás.
  - También podés escribir las medidas, girarla, espejarla, repetirla o copiarla a las demás caras. El edificio se actualiza solo en el mapa.
  - El original queda guardado: podés cambiar o sacar cada foto cuando quieras.

### A tener en cuenta
- El mapa necesita tener su lugar real puesto (Mapa, Lugar real). Si no lo tiene, la ventana te lleva ahí.
- La primera búsqueda en una región baja unos diez megabytes de alturas. Después quedan guardadas.
- Las fachadas son dibujos con aire de barrio, no las reales de cada casa. Para una real, usá tu foto.
- La foto va plana sobre la pared: conviene sacarla bien de frente.
- Cada zona puede tener hasta 1 km².
- Datos: © OpenStreetMap contributors, Overture Maps Foundation, Microsoft, Google Open Buildings, Esri.

## 0.4.1 - 2026-12-23

### Nuevo
- **Mover los cruces a mano**, inspirado en el mod Node Controller de Cities: Skylines. Elegí un cruce hecho por el editor y aparecen los círculos:
  - **Círculo grande de color:** mueve toda la calle tal como está. Con Ctrl va solo a lo largo y con Mayús solo de costado.
  - **Círculos chicos amarillos:** cada uno mueve una sola esquina, hacia adentro, hacia atrás o hacia el costado. Con doble clic vuelve a su lugar.
  - **Círculo negro:** gira la punta de la calle. Con Mayús va de a 10° y con Ctrl de a 1°.
- **Vista previa mientras arrastrás:** ves los cordones como van a quedar. Si se ponen rojos, no hay lugar y el cruce no cambia. En los cruces unidos se ve solo la calle que movés.
- Las esquinas que moviste se mantienen si rehacés, movés o girás ese cruce.

### Arreglado
- Los autos que doblan siguen derecho hasta la esquina antes de girar, en vez de pasar por arriba del cordón, cuando las calles terminan a distinta distancia.
- Una calle que se une a otra en ángulo cerrado ya no deja un bulto del otro lado.
- Un cruce unido que movés o girás mantiene su forma.

### A tener en cuenta
- Las esquinas movidas se pierden si usás "Rehacer los cruces de esta zona", o si dibujás otra calle encima de un cruce unido.
- Los cruces hechos en el editor de cruces complejos siguen con los círculos azules de antes.

## 0.4.0 - 2026-12-23

### Nuevo
- **Cruces calculados en conjunto.** Si varios cruces se van a tocar, se hace uno solo con la forma de las calles que dibujaste, sin importar el orden ni el ángulo.
- **Rehacer los cruces de esta zona.** Clic derecho sobre una calle o un cruce: rearma todos juntos los que hizo el editor a menos de 60 m. Se deshace en un solo paso.
- **Vista previa de los cruces** mientras dibujás: círculo verde si el cruce queda solo, amarillo si se junta con otros.
- **Modos de dibujo de calles:** recta, curva simple, curva compleja, manzanas y reemplazar.
- **Calles paralelas:** una segunda calle al lado de la que dibujás.
- **Rotondas ovaladas** (Carreteras > Rotonda > Ovalada): clic en el centro, en la punta y en el costado.
- **"Hacer un cruce aquí"** también une tres o más calles que terminan en un mismo lugar, alarga la que queda corta hasta 12 m y, si no puede hacer el cruce, dice por qué.

### Arreglado
- Dos calles muy juntas que llegan a una rotonda o a una curva cerrada ya no hacen un cruce que corta por adentro de la curva.
- Una calle que cruza otras dos un poco desfasadas las une a las dos en un solo cruce.
- "Hacer un cruce aquí" encuentra las calles largas que pasan por el clic.

### Cambiado
- El editor busca las actualizaciones en los releases de OpenAgus. Antes miraba los del openMapper original, que te habría reemplazado esta versión por una sin estos cambios.

### A tener en cuenta
- Los cruces unidos no tienen sendas peatonales, semáforos, líneas pintadas ni caminos para peatones.
- Rehacer una zona borra los semáforos y los ajustes de los cruces anteriores.
