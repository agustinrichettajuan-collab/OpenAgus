# Novedades de OpenAgus

Cada versión lleva acá sus notas. Cuando `Cargo.toml` trae una versión nueva, GitHub arma el
programa y publica el release con el texto de su sección.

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
