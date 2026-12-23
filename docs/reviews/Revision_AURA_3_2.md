# Revisión de AURA 3.2 y paso a la 3.3

22 de diciembre de 2026. Texto revisado: `docs/spec/archive/aura-3.2/`, en el commit `aa381dc`. Resultado: `docs/spec/aura-3.3/`. El detalle normativo, en inglés, está en su sección 0.5 (hallazgos R-25 a R-42, decisiones D34 a D47).

## 1. Cómo se hizo

Dos revisores trabajaron por separado. Uno atacó lo que AURA promete. El otro estudió Rattle, el lenguaje de Anthropic, para ver qué dice una buena especificación de garantías y qué le falta a la nuestra. Los hallazgos principales se repitieron después.

El primer texto de la 3.3 se volvió a atacar de la misma forma. Aparecieron 22 defectos más, 3 de ellos graves (el peor: un diálogo que escucha teclas impedía escribir espacios en sus campos). Están corregidos en el texto que se entrega; esa última corrección no ha tenido un tercer ataque.

Esta vez se ejecutó lo que ya se puede ejecutar:

| Qué | Con qué |
|---|---|
| Las reglas de estilo, como páginas escritas a mano | Chrome 153 y axe-core 4.14.1 |
| La tabla de elaboración (Apéndice B) | `veraic check`, nuestro propio verificador |
| Claves y campos controlados | React 19.3.1 |
| Los contraejemplos, su sintaxis | el reconocedor de la gramática |

Lo que no se pudo probar: refinamientos (esperan la etapa 3 de VERAI), Firefox, Safari, lectores de pantalla y código generado por AURA, que todavía no existe.

## 2. Lo que estaba mal

**Promesas que eran falsas:**

1. **El contraste se revisaba con un estado a la vez.** Un botón con el foco y con el puntero encima se aceptaba, y se pintaba a 4,01 donde hacen falta 4,5.
2. **Los colores revisados no eran los pintados.** El navegador pone sus propios colores si nadie se los quita: un enlace aceptado salía a 1,83, y un texto dentro de otro componente a 1,13.
3. **Se aceptaban controles sin nombre** para un lector de pantalla: `aria-label=" "`, un texto oculto, o `role="none"` en un botón.
4. **En una lista, las etiquetas se cruzaban.** El primer campo recibía los nombres de todos y los demás ninguno.
5. **La promesa de "sin ciclos" (U3) se podía burlar** guardando una función en una señal.
6. **Un programa podía mandar datos personales sin consentimiento,** llamando directamente a la operación interna de telemetría.
7. **Las reglas perdían información entre componentes:** una opción podía quedar fuera de su lista sin que nadie lo notara.

**Tablas que no se podían implementar:** ocho formas de la tabla de elaboración no pasan nuestro verificador. El ejemplo E.10, dado por bueno, no se podía construir.

**Lo que el texto no decía:** qué pasa con una petición cuando la pantalla que la hizo ya no está, si corre el reloj del primer estado, y a dónde va el foco del teclado.

**Ejemplos aceptados que no servían:** la lista de E.4 no se podía usar con teclado, el botón de E.11 no hacía nada, E.3 ignoraba un correo mal escrito sin avisar, y E.8 mostraba una respuesta ilegible como una lista vacía. Importa porque los ejemplos son lo que copia un modelo.

## 3. Lo que se tomó de Rattle

- **Una lista de lo aceptado y malo.** Rattle publica en qué casos un contrato demostrado dice menos de lo que parece. AURA tiene ahora la suya (E.12), con 27 casos: 21 ya se rechazan, avisan o quedaron resueltos, y 6 siguen abiertos y están escritos.
- **Quién es el adversario y qué debe leer una persona** (1.7): las máquinas de estados, los tipos de las props, los permisos y la primera parte del informe. El resto lo revisa el compilador.
- **Los permisos los da el proyecto, no el programa.** Para saltarse una regla hay que ponerlo en `aura.json`.
- **Qué pasa cuando algo se cancela,** escrito en el tiempo de ejecución.
- **Los errores dicen qué sí pasaría,** para que un modelo copie en vez de adivinar.
- **Evidencia en cada compilación:** comparar lo que se decidió con lo que el navegador pinta.

**Lo que no se tomó:** demostrar el generador hasta el código de máquina (es un trabajo de otro tamaño), contratos en un segundo lenguaje, y guardar veredictos entre compilaciones, que Rattle mismo señala como su parte más débil.

La diferencia honesta sigue siendo la misma: Rattle demuestra y AURA decide y prueba. La especificación lo dice así.

## 4. Qué cambia para quien escribe AURA

- `<progress>` pasa a ser un `div` con `role="progressbar"` y `fill`.
- Los campos y las casillas necesitan `ink`.
- Hay un estilo para lo seleccionado, `on selected` (#33).
- Un combobox sin su lista en pantalla queda como cerrado (#38).
- Hay dos operaciones nuevas de foco: `Dom.focusItem` y `Dom.restoreFocus`.
- Un componente externo o un `fail_open` necesita permiso en `aura.json`.

Los diez componentes del piloto siguen pasando la gramática.

## 5. Lo que sigue abierto

Está en E.12 y en la Parte IX: un nombre que no dice nada, una máquina a la que le falta un estado, límites de tiempo, un estado que solo se ve por el color, un diálogo que no atrapa el foco, y si los avisos se anuncian de verdad. Para esto último hay que probar con lectores de pantalla.
