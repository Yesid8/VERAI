# Revisión técnica de VERAI 5.0

Documento revisado: `VERAI_5_0_Especificacion_Completa.docx` (junio 2026), leído completo en su copia `repo-starter/docs/spec/VERAI_5_0_SPEC.md`.
Fecha: 24 de noviembre de 2026.
Propósito: decidir qué debe cambiar para una versión 5.1 antes de escribir código.
Criterio: el mismo que el documento se pone a sí mismo: que un implementador (humano o agente) pueda construirlo sin inventar semántica, y que cada regla haga lo que el texto dice que hace.

Identificadores: RV-01..RV-22. Las reglas se citan en la notación ASCII de la especificación.

## 1. Veredicto

La dirección de 5.0 es correcta y sus doce decisiones (D1..D12) sobreviven. Pero la garantía que 5.0 presenta como su reparación central, "el doble uso de un recurso afín queda excluido", **no se sigue de las reglas escritas**. Hay tres programas pequeños, dados abajo, que las reglas aceptan y que cierran dos veces el mismo archivo. Uno de ellos es el ejemplo E.4 del propio documento, que el texto dice que se rechaza con E-305.

Además, la gramática del Apéndice A no genera los ejemplos del Apéndice E, y el hito M0 (que es lo próximo que se va a ejecutar) consiste precisamente en implementar esa gramática.

Calificación como especificación lista para implementar: 3 de 5. Corresponde una **5.1**, no una 6.0: el cálculo sigue siendo lambda-QER5 y ninguna decisión se revierte. Es, eso sí, una revisión más profunda que la de AURA 3.0 a 3.1, porque cambian cuatro reglas de tipado.

Nota de nombres: 5.0 llama "ciclo 5.1" a lo que se gana si C-1 pasa el gate. Igual que en AURA, ese ciclo posterior al gate pasa a llamarse 5.2.

## 2. Hallazgos bloqueantes

### RV-01. El gate D2 mira el contexto equivocado

La regla:

```
(Handle)  Gamma1 | Sigma |- e => t ! <E | eps>
          Gamma2 | Sigma |- h <= Hnd[kappa](E, t, t') ! <>
          kappa = w  implies  Gamma1 restricted to {0, w}
```

Gamma1 son las variables **libres** de `e`. Pero lo que captura una continuación multishot es todo lo que está vivo entre el `do` y el handler, incluidos los recursos ligados **dentro** de `e`.

Contraejemplo (es E.4 escrito completo):

```
handle (let h:1 = openFile("a.txt", cap) in
        let c = do Choice.pick xs in
        closeFile(h))
with multishot handler { return x => x; pick(xs, k) => let _ = k 1 in k 2 }
```

Las variables libres del cuerpo son `cap` y `xs`, ambas en w, así que el gate pasa. Dentro, `h:1` se usa una vez, así que el conteo de usos pasa. En ejecución, `k` es `fn(y) => handle (let c = y in closeFile(v)) with ...` y se invoca dos veces: doble cierre. El hallazgo F-01 de la auditoría de 4.1 sigue abierto.

El Teorema 3.6 ("ninguna ligadura afín-1 aparece libre en la continuación capturada") es cierto de forma vacía: cuando llega el paso (op), la sustitución ya reemplazó `h` por su valor, y no queda ligadura que mirar.

Arreglo para 5.1. Es un problema conocido y tiene solución publicada: Tang, Hillerström, Lindley y Morris, *Soundly Handling Linearity*, POPL 2024, que encontró este mismo error en el lenguaje Links y lo corrigió con "control-flow linearity". Adaptado a VERAI:

- La disciplina se declara en el efecto, no en el handler: `effect multishot Choice { ... }`. Un handler de un efecto no declarado multishot recibe siempre `k` en multiplicidad 1.
- El gate se mueve a la secuenciación, que en ANF es solo (Let): si la fila de `e1` contiene una etiqueta multishot, entonces `Gamma2` (el contexto del resto del cómputo) debe estar restringido a {0, w}.
- E-305 se emite en ese punto, señalando el `do` y la variable afín viva.

### RV-02. Las cláusulas de operación de un handler profundo se ejecutan muchas veces y se tipan una

```
op(x:1 ta, k:kappa (...)) -> eo   with  Gamma_o, x:1 ta, k:kappa ... |- eo <= t' ! eps
=>  Gamma_r + Gamma_o |- handler{...} <= Hnd[kappa](E, t, t') ! <>
```

Con semántica profunda (B.2, regla (op)) el handler se reinstala alrededor de la continuación, de modo que la cláusula corre una vez **por cada operación realizada**. Un recurso afín capturado en `Gamma_o` se usa entonces una vez por operación.

Contraejemplo, sin multishot:

```
let h:1 = openFile("a.txt", cap) in
handle prog() with handler {
  return x => x;
  tick(u, k) => let _ = closeFile(h) in k ();
  read(u, k) => k 0 }
```

`prog` (E.2) hace `tick` dos veces. La regla acepta; en ejecución, doble cierre.

Arreglo: la conclusión debe ser `Gamma_r + w*Gamma_o` (las cláusulas de operación son cierres irrestrictos), y `w*Gamma_r` además cuando el efecto es multishot.

### RV-03. La afinidad es opcional por ligadura, no una propiedad del recurso

En 5.0 la multiplicidad vive en los binders. Nada impide ligar el resultado de `openFile` en w:

```
let h = openFile("a.txt", cap) in
let _ = closeFile(h) in closeFile(h)
```

Con anotación `h:w` la regla (Let) lo acepta, porque el contexto de `openFile(...)` solo contiene `cap:w`. Sin anotación es peor: H.3 paso 3 infiere la multiplicidad "por conteo de usos, w salvo que el uso sea 0 o 1", así que dos usos producen w y el doble cierre se acepta en silencio. El E-301 que promete E.3 solo aparece si el programador escribe `:1` a mano.

El equipo que escribió AURA 3.1 ya tropezó con esto y lo parchó en su lado (AURA 3.1, sección 2.3: tipos token "afines por elaboración"). El arreglo pertenece al núcleo.

Arreglo: un **techo de uso por tipo**.

- Declaración `affine type T` (y tipos abstractos afines de la biblioteca: FileH, y los tokens de AURA).
- `ceil(t)` en {1, w}, calculado estructuralmente: un par, suma o datatype que contiene un tipo afín es afín.
- Regla lateral en todo binder: `m <= ceil(t)`. Violación: E-301 si viene de uso, E-306 si viene de anotación.
- Restricciones simples en 5.1: las variables de tipo solo se instancian con tipos de techo w; `Ref t` exige techo w. Levantarlas (polimorfismo de clase, con clases de tipo lineal e irrestricto, como en System F° de Mazurak, Zhao y Zdancewic o en Alms de Tov y Pucella) queda como problema abierto.
- La inferencia de H.3 respeta el techo: dos usos de una variable de tipo afín es error, no w.

### RV-04. Las variables ligadas por patrón siempre tienen multiplicidad 1

```
(MatchPair)  Gamma1 |- a => (t1,t2)     Gamma2, x:1 t1, y:1 t2 |- e <= s ! eps
```

Lo mismo en (MatchSum), en (MatchData) por defecto, y en los parámetros de las cláusulas de handler. Consecuencia: `match p with (x, y) => x + x` se rechaza aunque `p` sea un par de enteros ligado en w. Cualquier función sobre listas que use dos veces la cabeza o la cola es E-301.

Esto no es un problema de solidez sino de que el lenguaje rechaza la programación funcional ordinaria. Y contamina el experimento: en C-1 un LLM va a escribir exactamente ese código en los tres brazos.

Arreglo: eliminación escalada, estándar en QTT y Linear Haskell. El `match` lleva una multiplicidad m (inferida del uso de las variables del patrón): conclusión `m*Gamma1 + Gamma2`, variables ligadas a `m * (multiplicidad declarada del campo)`. Si el tipo del escrutinio tiene techo 1 (RV-03), m debe ser 1.

## 3. Hallazgos mayores

### RV-05. La garantía afín no tiene teorema

Las afirmaciones V1..V4 son: no atascarse, contención de efectos, refinamientos, sesiones TCLP. Ninguna dice "un valor afín se usa a lo sumo una vez". Por eso RV-01, RV-02 y RV-03 no contradicen ningún teorema enunciado. Arreglo: semántica instrumentada (cada valor de tipo afín lleva un contador; usarlo lo incrementa), **Afirmación V5 (solidez de uso)**: el contador nunca pasa de 1, y una prueba de propiedades que la sondea, como PT-2 sondea Progress.

### RV-06. La gramática del Apéndice A no genera los ejemplos del Apéndice E

Faltan o se contradicen:

1. No hay forma de declarar datatypes con constructores (`decl` solo tiene alias `type T = ty`), aunque las reglas, el AST de H.2, los patrones y la totalidad los suponen.
2. No hay expresión de par `(e, e)` ni unidad `()`; E.8 usa ambas.
3. `def twice[a, r](...)`: no hay lista de parámetros de tipo en `decl`, ni distinción sintáctica entre variable de tipo y de fila.
4. `param*` no tiene comas; todos los ejemplos las usan. No se dice cómo se desazucara una definición o una llamada de varios argumentos.
5. La multiplicidad por defecto de un parámetro sin anotar no está dicha.
6. El no terminal `handler` no es alcanzable desde `expr`.
7. Las etiquetas son `tyid` (mayúscula), pero los efectos incorporados son `io` y `st`.
8. Faltan literales, precedencia de operadores, comentarios, `inl`/`inr`, constructores de lista.
9. `module`/`import` no tienen semántica en ninguna parte.

M0 pide "punto fijo parse-print-parse sobre 100 programas". Hoy eso obliga a inventar. Este es el hallazgo más urgente en la práctica, y es también la pieza de la que depende AURA.

### RV-07. La inferencia de multiplicidad contradice la regla (Let)

H.3 paso 3 infiere m = 0 cuando el uso es 0. (Let) exige que una ligadura con m = 0 tenga lado derecho puro. Entonces `let _ = do Counter.tick () in ...` (E.2) se rechaza. Arreglo: inferir 1 cuando el uso es 0 o 1 (lo afín permite descartar); 0 solo por anotación explícita.

### RV-08. El núcleo de términos de prueba no está especificado

`a by pf` exige `pf <= Proof(phi)`, pero `Proof` no está en la gramática de tipos, ni en el enum `Type` de H.2, ni tiene reglas en el Apéndice C ("normativo, completo"). Tampoco se dice cómo llega a un solver sin cuantificadores la definición de una función total "reflejada". E.6 (sortedness) no se puede implementar con el documento.

Arreglo que además reduce alcance: eliminar el kernel. Un lema es una función `total` cuyo resultado es `{u: Unit | phi}`; llamarlo en un `let` añade `phi` instanciada a las hipótesis del camino; la inducción es la recursión estructural que el verificador de totalidad ya comprueba; `unfold f(a)` añade una instancia concreta de la ecuación de `f`. Todo queda en QF_UFDTLIA con instancias cerradas, que es lo que D5 quería.

### RV-09. Sujetos de refinamiento: la definición prohíbe lo que los ejemplos usan

La Definición 4.1 y la gramática restringen `{x:B | phi}` a tipos base. E.6 refina `List Int`. E.7 usa `Vec n Int`, un tipo indexado por un valor que no existe en la gramática de tipos. Arreglo: admitir como sujeto los datatypes de primer orden (ya están en la lógica del solver) y reescribir E.7 con `{l: List Int | len(l) = n}`.

### RV-10. Progress solo habla de programas que no hacen nada

El Teorema 3.1 exige fila vacía. Pero `new`, `get` y `put` llevan la etiqueta `st`, la E/S lleva `io`, y ninguna de las dos tiene handler: son primitivas con reglas de reducción directas. Un programa que reserva una referencia no tiene fila vacía y queda fuera de V1. Tampoco se dice qué firma y qué fila admite `main`. Arreglo: fila primitiva P = {st, io}; Progress para filas contenidas en P; firma de `main` fijada.

### RV-11. No hay tabla de operaciones primitivas

"lit : B per signature", pero la signatura no está. Sin ella no se sabe: qué hace `/` con divisor cero (si se atasca, Progress es falso; si exige `{d | d != 0}`, hay que decirlo), qué da la resta en Nat, cómo se codifica Nat en LIA, ni qué se puede decir de un `Str` en un predicado (QF_UFDTLIA no tiene teoría de cadenas: solo igualdad sobre un sort no interpretado). RW-4 remite a una semántica "fijada en 2.1" que 2.1 no contiene.

### RV-12. El tipo de handler está incompleto

`Hnd[kappa](E, t, t')` no aparece en la gramática de tipos ni en el enum de H.2, y no registra la fila `eps` de sus cláusulas. Como en ANF el handler llega a (Handle) como un átomo, un handler pasado por variable pierde sus efectos y la contención de efectos (V2) deja de seguirse. Arreglo: `Hnd(E, t, t', eps)`, en gramática, enum y reglas.

### RV-13. Huecos y recursos afines

La regla (Hole) no dice cuánto uso consume un hueco ni cómo se reparte una variable afín entre dos huecos hermanos, por ejemplo `(?h1, ?h2)` con `x:1` en alcance. Si ambos reciben `x`, rellenar los dos produce doble uso y el Lema 5.3 es falso. Arreglo: un hueco consume todo su `Gamma_h`; los huecos se rellenan en orden fijo (izquierda a derecha) y el contexto de cada uno se recalcula con lo que sobró de los anteriores. La máquina de estados de F.2 ya vuelve a CONTEXT tras cada Commit, así que encaja.

### RV-14. Las "alternativas" de CheckReply no tienen algoritmo

El servidor devuelve "hasta N rellenos admisibles ya comprobados, ordenados por tamaño de AST". Producirlos es síntesis de programas y H.7 no dice cómo. Dos problemas más: ordenar por tamaño favorece rellenos triviales que tipan y no hacen nada útil, y en C-1 no se podrá separar el efecto del protocolo del efecto del enumerador. Arreglo: especificar un enumerador acotado de profundidad 1 (variables en alcance del tipo pedido, constructores aplicados a huecos nuevos, lambda con hueco, aplicación de funciones en alcance) o cortarlo; y medir con y sin alternativas.

### RV-15. El experimento C-1 puede pasar sin demostrar valor

- La métrica primaria es "rendimiento bien tipado". El brazo C solo confirma incrementos bien tipados, así que la comparación es casi tautológica. La primaria debe ser corrección funcional contra pruebas ocultas por tarea.
- Todos los brazos están dentro de VERAI. Falta la línea base que la auditoría de 4.1 ya señaló ("las dos contribuciones son agnósticas del lenguaje"): las mismas tareas en un lenguaje tipado existente con reintento. La más directa es Haskell con los typed holes de GHC, que ya devuelve ajustes válidos para un hueco.
- "Mismo presupuesto de tokens que B" contra "6 intentos": unidades mezcladas.
- No se fijan muestras por tarea, temperatura ni semillas.
- "IC del 95% no solapados" no es la prueba que corresponde a un diseño pareado; debe ser el IC de la diferencia pareada.

### RV-16. Artefactos citados que no están en el documento

El mismo defecto que la auditoría llamó "apéndices fantasma", en forma suave:

- F.3 da la tabla de diagnósticos como delta "respecto de 4.1". Los códigos E-101..E-203, E-301, E-302, E-502, E-505, E-601 se usan y nunca se tabulan. CLAUDE.md manda usar "los códigos del Apéndice F.3".
- B.2: las reglas de congruencia están "en el código, crate verai-eval", que no existe.
- 5.1 cita Hazel "en el Apéndice I"; no hay Apéndice I (la bibliografía es el G).
- D.6: las pruebas de las reescrituras están "en el repositorio".

## 4. Hallazgos menores

- **RV-17.** "(S-Ref) via (R-Sub)" es ambiguo. Si se lee como subtipado covariante de `Ref`, es el error clásico de referencias covariantes. Decir explícitamente que `Ref` es invariante y renombrar la regla de refinamientos.
- **RV-18.** DT-2 pide comparar "todos los términos hasta tamaño 30". Es inviable por combinatoria. Exhaustivo hasta un tamaño pequeño y muestreo aleatorio hasta 30.
- **RV-19.** Una ligadura con m = 0 exige lado derecho puro, pero puro no es total: si diverge, el programa borrado termina donde el original no. Exigir valor o función total.
- **RV-20.** Recorte de alcance. Tres piezas no aportan al entregable de la fase (la medición C-1) y sí al camino crítico: `verai-simplify` con sus cuatro reescrituras y sus pruebas de equivalencia, el evaluador big-step con DT-1, y el modo máscara de TCLP. Moverlas al registro de eliminados.
- **RV-21.** Renombrar a 5.2 el ciclo posterior al gate.
- **RV-22.** "Latencia p95 de VC < 200 ms" es un umbral inventado dentro de una Definition of Done. Pasarlo a benchmark, como se hizo con los números de AURA.

## 5. Lo que AURA 3.1 necesita y 5.1 puede dar de una vez

AURA 3.1 (Anexo H.0) deja anotadas tres peticiones "upstream" a VERAI y dos parches propios. En 5.1 se resuelven en origen:

| Necesidad de AURA 3.1 | Dónde va en 5.1 |
|---|---|
| Puntos de extensión en el parser para producciones nuevas de `decl`, `ty`, `expr` | Contrato de `verai-syntax` (H.1), junto con RV-06 |
| Interfaz para registrar handlers y primitivas nativas en el evaluador | La misma que necesitan `io` y `st` (RV-10, RV-11) |
| Exponer la fila inferida de una definición comprobada | API de `verai-types` (H.2) |
| Registros y secuenciación `e1; e2` (AURA los añade en su A.6) | Gramática de superficie (RV-06) |
| Tipos token "afines por elaboración" (AURA 2.3) | `affine type` (RV-03); AURA borra su regla |

## 6. Qué cambia de decisión en decisión

| Decisión 5.0 | En 5.1 |
|---|---|
| D1 afinidad | Se mantiene; se añade techo de uso por tipo (RV-03) y eliminación escalada (RV-04) |
| D2 gate multishot | Se reescribe: disciplina en el efecto, gate en la secuenciación (RV-01); cláusulas escaladas (RV-02) |
| D3 filas | Sin cambio |
| D4 cuantificación | Sin cambio; se corrige E.7 (RV-09) |
| D5 phi-0 sin cuantificadores | Se mantiene; sujetos datatype (RV-09); lemas en vez de kernel (RV-08) |
| D6 ANF | Sin cambio |
| D7 capacidades | Sin cambio; firma de `main` (RV-10) |
| D8 sin PPOP | Se amplía: sin simplificador en la fase (RV-20) |
| D9 TCLP sobre huecos | Se mantiene; recursos en huecos (RV-13); alternativas (RV-14); sin modo máscara (RV-20) |
| D10 solver fijado | Sin cambio |
| D11 recortes | Se añaden big-step, simplificador, modo máscara |
| D12 Rust / Lean | Sin cambio; V5 entra en la pista de mecanización (RV-05) |
| Nuevas | Completitud del documento (RV-06, RV-11, RV-16); C-1 con línea base y métrica funcional (RV-15) |

## 7. Lo que esta revisión no hizo

No se ejecutó nada: no hay implementación. Los tres contraejemplos de la sección 2 están derivados a mano contra las reglas tal como están escritas; son cortos y vale la pena que quien implemente los convierta en las primeras pruebas de regresión de 5.1. No se revisó la pista de mecanización ni se intentó probar que las reglas corregidas son sólidas: los arreglos propuestos siguen diseños publicados, pero su adaptación a lambda-QER5 queda como obligación de prueba, igual que el resto del Apéndice D.
