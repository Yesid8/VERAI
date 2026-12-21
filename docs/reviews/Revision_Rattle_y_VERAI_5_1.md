# Rattle frente a VERAI 5.1: qué aprender y qué cambiar

Revisión del 19 de diciembre de 2026, sobre `main` en `a2cef75` (etapa 0 cerrada) y sobre el repositorio `anthropics/rattle` tal como se publicó el 17 de diciembre de 2026. Fuentes de Rattle leídas: `README.md`, `AGENTS.md`, `rattle/docs/GUIDE.md`, `rattle/docs/THREAT_MODEL.md`, `rattle/docs/THREAT_MODEL_DETAILS.md` (secciones "The adversary" y "Contracts that mislead"), `skills/rattle/SKILL.md` y `antt/docs/what-accepted-says.md`. No se ejecutó Rattle.

## 1. Resumen

Rattle y VERAI parten de la misma tesis: cuando un modelo escribe el código, la verificación tiene que ser mecánica. Las dos coinciden también en la división del trabajo que eso implica: **la persona revisa los contratos, el modelo escribe los cuerpos y el verificador une las dos cosas**. Rattle lo dice explícitamente en su modelo de amenazas; VERAI lo tiene implícito en el diseño de TCLP, pero no lo dice.

Donde difieren es en el terreno. Rattle es un lenguaje de sistemas con asistente de pruebas propio, verificado hasta los bytes del ejecutable. VERAI es un núcleo pequeño con un fragmento decidible que se descarga por SMT sin pruebas escritas a mano, efectos algebraicos y un protocolo de huecos. No compiten, y VERAI no debe moverse hacia el terreno de Rattle.

La revisión encuentra **once mejoras** concretas para VERAI. Ninguna toca el cálculo: son garantías que conviene enunciar, avisos que el verificador puede dar gracias a que su fragmento es decidible, y herramientas para el ciclo con modelos. Siete se apoyan directamente en lo que Rattle hace o documenta; cuatro aprovechan algo que VERAI puede hacer y Rattle no.

Nota de procedimiento: I.7 reserva el nombre "5.2" para el ciclo posterior a la medición (y RV-21 vigila el uso de los números de versión). Estas mejoras se proponen como **enmiendas dentro de 5.1**, cada una con su entrada en DECISIONS.md, como se hizo en la etapa 0 con D-006 a D-012.

## 2. Qué es Rattle, en lo que importa aquí

- **Lenguaje.** Sintaxis, tipos, MIR y biblioteca estándar siguen a Rust; añade tipos dependientes. Los contratos son cláusulas `requires` y `ensures` escritas en AnTT, una teoría de tipos cúbica con asistente de pruebas.
- **Pruebas.** El compilador convierte los contratos en metas sobre el MIR. Las metas se cierran con tácticas (`auto`, `grind`, `grind_qf`, `omega`), lemas escritos a mano por inducción e invariantes de bucle en archivos aparte. La salida de cada compilación nombra cada meta abierta y los hechos que puede usar.
- **Recursos.** Los tipos son **lineales por defecto** (consumir exactamente una vez); con `Drop` pasan a afines y con `Copy` a irrestrictos.
- **Niveles de contrato.** Sin contrato (seguro, pero puede entrar en pánico o no terminar), `#[never_panics]`, `#[total]` y `#[unconfined]` (puede hacer entrada y salida). Cada uno es un mecanismo distinto, y unificarlos con un sistema de efectos figura como pregunta abierta.
- **Lo confiado.** El kernel y el elaborador de AnTT, el paso de la fuente al MIR (que no tiene semántica formal), los modelos de x86 y Linux, Bazel y las cachés. El verificador de préstamos y el generador de pruebas no son confiables, porque AnTT revisa lo que producen.
- **El adversario.** Es el autor de las pruebas, "equivocado, perezoso o buscando un atajo". Las pruebas no pueden tener huecos ni declarar axiomas, y las especificaciones no pueden depender de ellas. Los contratos los tiene que leer una persona.
- **Huecos conocidos que documentan.** Cachés obsoletas que aceptaron afirmaciones falsas; axiomas propios cuyo significado depende del orden de construcción; y una lista de unas cincuenta formas en que un contrato puede decir menos de lo que parece, sin aviso alguno (por ejemplo, `Some LIMIT` en un patrón liga una variable nueva y acepta cualquier `Some`).
- **Para agentes.** Dos Agent Skills con el ciclo de trabajo, reglas contra trampas ("nunca pases debilitando un contrato"), una tabla de cómo se ven los valores dentro de los contratos y un consejo: un contrato puede ser demasiado débil y aun así probarse, así que rompe el cuerpo a propósito y comprueba que la compilación lo rechaza.
- **Pruebas del propio sistema.** Comparación del front end con otro compilador, fuzzing del backend contra el intérprete de MIR y auditorías en las que agentes de IA intentaron romper casi todo el compilador; encontraron decenas de fallos fuera del backend verificado.
- **Estado.** Vista previa de investigación, sin mantenimiento ni contribuciones externas, solo x86-64 Linux.

## 3. Comparación punto por punto

| Tema | Rattle | VERAI 5.1 | Valoración |
|---|---|---|---|
| Contratos | `requires`/`ensures` en AnTT, vocabulario en `specs/` | Tipos refinados en la firma, en el propio lenguaje | Equivalentes en función; VERAI más pequeño y legible |
| Descarga | Tácticas, lemas e invariantes a mano | SMT sobre un fragmento decidible, lemas como `total def` | Elección deliberada de VERAI (D19); se mantiene |
| Recursos | Lineal por defecto | Afín; "no leak freedom" (1.5) | Rattle confirma el valor de lo lineal; ver propuesta P5 |
| Efectos | Pregunta abierta | Filas con un disparo y múltiples disparos | **Ventaja clara de VERAI** |
| Totalidad | `#[total]` | `total def`, `decreases` | Equivalentes |
| Axiomas del usuario | Prohibidos en `proofs/`; permitidos por crate con lista | Imposibles: `primitive` solo en el preludio (A.2) | VERAI más estricto |
| Huecos | `?` en las pruebas | `?nombre` en el programa, con protocolo (TCLP) | VERAI lo hace parte del lenguaje |
| Qué puede tocar el modelo | Todo; la revisión humana protege los contratos | Solo expresiones en huecos; las firmas no se pueden tocar | **Ventaja de VERAI, pero no está enunciada** (P2) |
| Hechos en cada meta | Se imprimen con cada meta abierta | `hypotheses` en ContextReply; no en el diagnóstico de E-505 | Hueco en VERAI (P8) |
| Contramodelos | `grind_qf` y `omega` imprimen valores | E-505 con contramodelo | Equivalentes |
| Modelo de amenazas | Documento propio, con huecos conocidos | Repartido en 1.3, 1.5, 4.3, H.5 y H.6 | Hueco en VERAI (P1) |
| Lista de supuestos de cada veredicto | Se imprime y se guarda en `NAME.verdict.axioms` | No existe | Hueco en VERAI (P9) |
| Caché de veredictos | Hueco conocido documentado | "Results cached by obligation hash" (H.6), sin más detalle | Riesgo en VERAI (P6) |
| Certificados | Términos de prueba revisados por un kernel | Pista M-c de I.5: comprobador independiente de certificados del solver | Ya previsto en VERAI |
| Guía para agentes | Dos Agent Skills | `CLAUDE.md` para quien implementa; nada para quien programa en VERAI | Hueco en VERAI (P3) |
| Sintaxis | Rust, conocida por los modelos | Propia | Riesgo ya listado en las amenazas de C-1 (I.6) |

## 4. Lo que VERAI ya hace mejor, y conviene conservar

1. **Efectos.** Lo que Rattle deja como pregunta abierta (unificar llamadas al sistema, pánicos y no terminación en un sistema de efectos) es el centro de VERAI. Es su diferenciador más fuerte frente a Rattle.
2. **Ningún axioma de usuario.** Un programa de VERAI no puede introducir un supuesto: `primitive` solo se acepta en el preludio y en la extensión de un host.
3. **El modelo no puede tocar los contratos.** En TCLP los huecos son expresiones y las firmas vienen fijadas por el programa inicial. Rattle protege los contratos con reglas de construcción y revisión; VERAI lo hace por estructura.
4. **Pocas trampas de lectura en los contratos.** De la lista de Rattle de contratos engañosos, casi nada se aplica a VERAI: los predicados no tienen patrones, la aritmética es la de los enteros (sin el `-` que se detiene en 0 ni la división por cero que da 0), la división solo admite literales distintos de cero, y en los patrones de expresión las mayúsculas son siempre constructores (un constructor desconocido es E-202). La única trampa que sí se aplica es la de los nombres repetidos (P4).
5. **Verificación automática.** Sin pruebas a mano, el verificador puede intentar por su cuenta cosas que en Rattle exigirían trabajo humano: comprobar si un contrato es vacío o demasiado débil (P7 y P10).

## 5. Propuestas

Cada propuesta indica la etapa en la que conviene hacerla, el texto de la especificación que cambia y cómo se comprueba. Están ordenadas por etapa.

### Antes de la etapa 1 (solo documentación)

**P1. Modelo de amenazas y base de confianza (nueva sección 1.7 y un registro de huecos).**
Una sección de una página que reúna lo que hoy está disperso, con la estructura que usa Rattle:
- *Qué garantiza un veredicto "aceptado"*: V1 a V5, más V6 (P2), con sus condiciones.
- *Qué se confía*: el solver fijado (D10, V3), el comprobador del núcleo, el intérprete, las primitivas del preludio y las de cada host (H.5), y la caché de obligaciones (P6). El elaborador **no** es confiable, porque el núcleo revisa lo que produce (E-903); conviene decirlo, porque es una virtud del diseño.
- *El adversario*: quien escribe los cuerpos (en la práctica, un modelo) puede estar equivocado o buscar un atajo. Lo que la persona tiene que leer son las firmas, los alias que usan y las funciones totales que reflejan.
- *Qué no se afirma*: lo que ya dicen 1.5 y 6.1.
Junto a ella, un archivo `SOUNDNESS.md` en la raíz del repositorio, de solo añadir, con cada defecto de solidez encontrado, su estado y su regresión. `veraic doc-check` comprueba que cada entrada nombra una regresión que existe.
*Cambia:* Parte I (nueva 1.7), I.4. *Comprobación:* RV-16 ampliado.

**P2. Preservación de contratos como afirmación (Claim V6, Teorema 5.5).**
Enunciar lo que el diseño ya garantiza: *en una sesión TCLP que llega a Done, cada declaración del programa final tiene exactamente la firma, el contrato y la medida `decreases` que tenía en el GenerationRequest.* La prueba es casi inmediata (un Commit solo sustituye expresiones por huecos), pero enunciarlo convierte la división del trabajo en una garantía y hace trivial el criterio (b) de la métrica principal de C-1. Añadir a 1.1 una frase con la división del trabajo: la persona lee las firmas; el modelo escribe los cuerpos.
*Cambia:* 1.1, 1.3, 5.2, D.5. *Comprobación:* regresión nueva que compara las firmas del programa final con las del inicial en todas las sesiones de PT-5.

**P3. Una Agent Skill para programar en VERAI, que sea a la vez la referencia de C-1.**
`skills/verai/SKILL.md`, en el formato de Agent Skills, escrita desde la especificación, con lo que Rattle demuestra que sirve: el ciclo de trabajo (escribir, comprobar, leer el contramodelo, corregir), las reglas contra trampas (nunca debilitar un contrato ni cambiar una firma), una tabla de cómo se ven los valores dentro de un predicado (Int sin límites, Str como sort no interpretado, datatypes como datatypes del solver, lo que no es refinable), cómo leer un contramodelo (valores reales indican un error o un contrato débil; valores imposibles, un hecho que falta), el modismo del lema (`let _ = lema(...) in`) y una tabla de errores frecuentes con su corrección.
I.6 ya exige que cada brazo de C-1 reciba una referencia del lenguaje con el mismo presupuesto de tokens: la skill congelada es esa referencia para los brazos A a C. Se escribe en la etapa 1 y se completa en cada etapa.
*Cambia:* H.1 (carpeta `skills/`), I.2 (entregable de las etapas 1 a 4), I.6. *Comprobación:* `veraic doc-check` verifica que cada código y cada comando que la skill nombra existen.

### Etapa 2

**P4. Nombres repetidos en los contratos (E-210).**
La trampa de Rattle que sí se aplica a VERAI: en `def f(x: Int) : {x: Int | x >= 0}`, la `x` del resultado tapa al parámetro, y el contrato dice algo distinto de lo que parece. Regla propuesta: el ligador de un tipo refinado solo puede repetir el nombre de la variable que refina (como en `d: {d: Int | d != 0}`, que usan los ejemplos), y el ligador de un `forall` y el del resultado no pueden repetir ningún nombre en alcance. Lo demás es E-210.
*Cambia:* 4.1, F.5. *Comprobación:* tres pruebas golden; los ejemplos de E siguen aceptados.

**P5. Recursos que nunca se consumen (W-310) y lo lineal como problema abierto (OP-11).**
Rattle eligió lo lineal por defecto. VERAI no debe cambiar el cálculo ahora: la combinación de tipos lineales con manejadores que abortan es un problema abierto, y D14 ya resuelve lo afín con múltiples disparos. Pero sí conviene llevar al núcleo el aviso que AURA tiene por su cuenta (UI-302): un ligador de tipo afín con uso 0 en todo su alcance se descarta sin consumirse, y el verificador ya conoce ese uso. AURA pasa a mostrar W-310 con su propio mensaje, como ya hace con E-301 (UI-301). El caso por caminos (consumido en una rama y no en otra) queda para después, porque el máximo de usos de D1 lo oculta.
*Cambia:* 6.1, 6.2 (OP-11), F.5; AURA 2.3 y su tabla de códigos. *Comprobación:* tres pruebas golden y la regresión de AURA de UI-302.

### Etapa 3

**P6. La caché de obligaciones, en la base de confianza.**
Rattle documenta que cachés obsoletas le hicieron aceptar afirmaciones falsas. H.6 dice "results cached by obligation hash" sin decir qué entra en esa clave. Propuesta: la clave cubre el texto completo de la consulta con sus declaraciones, la lógica, el hash del binario del solver y los límites de tiempo y memoria; un veredicto se escribe en la caché solo después de leerse de vuelta; `veraic check --no-cache` existe, y el veredicto de CI y el de C-1 se obtienen sin caché.
*Cambia:* H.6, H.7, I.6. *Comprobación:* una regresión cambia el hash fijado del solver y exige que nada se lea de la caché.

**P7. Contratos vacíos (W-509 y W-510).**
Como el fragmento es decidible, el verificador puede detectar dos contratos que no dicen nada, con una consulta cada uno:
- **W-509**: las refinaciones de los parámetros son insatisfacibles juntas, así que cualquier cuerpo se acepta. Rattle lo menciona ("un `requires` que ningún llamador puede cumplir no dice nada") pero no lo detecta.
- **W-510**: la refinación del resultado se cumple para cualquier valor de su tipo base bajo las hipótesis de los parámetros, así que no restringe nada.
Un UNKNOWN o un tiempo agotado no produce aviso. Son avisos, no errores: un lema puede ser legítimamente trivial.
*Cambia:* 4.3, F.5, H.6. *Comprobación:* tres pruebas golden por código.

**P8. El diagnóstico de una obligación dice qué se tenía que probar y con qué.**
Rattle imprime cada meta con los hechos disponibles; VERAI los da al abrir un hueco (`hypotheses` en ContextReply), pero no cuando una obligación falla. Propuesta: añadir al Diagnostic de F.1 un campo opcional `obligation: { goal, hypotheses, origin }` para E-502, E-505 y E-508, donde `origin` dice qué generó la obligación (el argumento 2 de una llamada a `f`, el resultado de la definición, la medida en una llamada recursiva). Es la información que un modelo necesita para corregir, y alimenta C-2.
*Cambia:* F.1, H.2 (`Diag` ya tiene `notes`), 4.3. *Comprobación:* la sesión de F.3 se amplía con el campo; regresión de forma.

**P9. Cada veredicto lista sus supuestos.**
Como Rattle con sus axiomas: `Checked` gana un campo `assumptions` con el hash del solver, las primitivas de host que el programa usa con su tipo, si hubo modo sin refinaciones y si se usó caché. `veraic check` lo imprime y TCLP lo devuelve en Done. Una persona sabe así de qué depende cada "aceptado".
*Cambia:* H.4, F.1 (Done), P.5. *Comprobación:* golden de la salida en un programa con y sin primitivas de host.

### Etapas 4 y 5

**P10. Sonda de contratos débiles (`veraic probe`, W-511).**
El consejo de Rattle ("rompe el cuerpo a propósito y comprueba que se rechaza") se puede automatizar en VERAI porque no hay pruebas a mano: la sonda reemplaza el cuerpo de una definición por cuerpos triviales de su tipo (un literal, un constructor sin argumentos, un parámetro del mismo tipo) y avisa si alguno se acepta. Por ejemplo, `def ordenar(xs: List Int) : {r: List Int | ordenada(r)}` acepta `Nil`, y la sonda lo dice. Usos: una comprobación previa en TCLP (el GenerationRequest avisa de que el contrato de la tarea admite un cuerpo trivial) y un filtro en la admisión de tareas de C-1, que reduce la tasa de "verificado pero incorrecto" que I.6 mide.
*Cambia:* 5.2, F.5, I.6 (admisión de tareas). *Comprobación:* golden con contratos fuertes y débiles.

**P11. Auditoría adversarial al salir de las etapas 2 y 3 (AT-1).**
Rattle encargó a agentes atacar su compilador, y encontraron decenas de fallos. VERAI ya tiene las sondas mecánicas (PT-2, PT-4, FT-1); falta la parte dirigida: en cada salida de etapa, una sesión en la que agentes intentan que el verificador acepte un programa que llega a E-902 o E-904, que viola su contrato en FT-1 o que contradice V6. Cada éxito es un defecto de solidez de I.4 y se queda como regresión.
*Cambia:* H.8, I.2 (criterios de salida de las etapas 2 y 3). *Comprobación:* el informe de la auditoría en DECISIONS.md, como el piloto de AURA (R-19).

## 6. Lo que no conviene copiar

- **Un asistente de pruebas con kernel.** D19 lo retiró a propósito: VERAI apuesta por un fragmento que se decide solo, y eso es lo que le permite P7 y P10. Para no confiar ciegamente en el solver ya existe la pista M-c de I.5 (corrijo lo que dije en la conversación anterior: esa idea ya estaba en la especificación).
- **Compilar a código nativo verificado.** Está fuera del alcance de un proyecto de aficionados y de lo que C-1 necesita medir.
- **La sintaxis de Rust.** Daría a los modelos ventaja de memoria, pero borraría la notación de efectos y multiplicidades, que es lo que VERAI aporta. El riesgo ya está declarado como amenaza (1) de C-1, que es donde corresponde medirlo.
- **Notación Unicode en los contratos.** VERAI es ASCII (A.1) y así debe seguir.
- **Rattle como brazo de C-1.** Hoy no es viable: sin mantenimiento, solo x86-64 Linux, horas de construcción. Dafny sigue siendo la base de I.6.

## 7. Consecuencias para AURA 3.2

- **UI-302** pasa a ser la versión de AURA de W-310 (P5), y AURA borra su lint propio, como D28 borró su regla de afinidad.
- **El modelo de amenazas** de P1 tiene su par en AURA: el runtime, el código React generado y las primitivas de host son confiables; las reglas de accesibilidad afirman solo lo que dice cada regla R1 a R12, nunca que se "cumple WCAG". Conviene una sección equivalente cuando empiece la Stage S.
- **La skill** de P3 tendrá una hermana para AURA cuando exista su TCLP-UI.

## 8. Recomendación

Adoptar ahora P1, P2 y P3, porque son documentación, no cuestan código y fijan lo que VERAI garantiza antes de que exista el verificador. Registrar P4 a P11 como issues con la etiqueta de su etapa, para que cada una entre cuando su etapa empiece, con su entrada en DECISIONS.md.
