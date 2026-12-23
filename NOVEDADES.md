# Novedades de OpenAgus

Cada versión lleva acá sus notas. Cuando `Cargo.toml` trae una versión nueva, GitHub arma el
programa y publica el release con el texto de su sección.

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
