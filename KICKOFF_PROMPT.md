# Prompt de arranque para Claude Code (copiar y pegar)

Los prompts de las etapas 0 y 1 de VERAI y del piloto de sintaxis de AURA ya se cumplieron; están en el
historial de git. Este es el de la etapa siguiente, sacado del Anexo I.2 de VERAI 5.1.

## VERAI, etapa 2 (Check)

Lee CLAUDE.md, CONTRIBUTING.md y STATUS.md. Después, en docs/spec/verai-5.1/ y en el orden de H.0:
README.md, 09-implementation-contract.md (H.2, H.3, H.4, H.8 y H.9), 06-typing-rules-and-proofs.md
(Apéndice C completo), 05-semantics.md (B.5), 01-core-calculus.md (2.2 a 2.7), 04-grammar-and-prelude.md
(A.7 y P.2) y 08-protocol-and-diagnostics.md (F.5). En DECISIONS.md, D-017 a D-021. El issue #49
tiene tres propuestas para la especificación que corresponden a esta etapa.

Tu tarea es la etapa 2: el comprobador de tipos y efectos, sin refinamientos.

Se construye (I.2):
1. Lo que falta de verai-elab, que son sus pasos dirigidos por tipos: registros, inferencia de
   instanciaciones y las multiplicidades de los `let` que no la escriben.
2. verai-types en modo NoRefinements: tipos, filas y sus clases, techos y cuenta de usos, la puerta de
   los efectos multishot, la regla de captura, manejadores y continuaciones, polimorfismo,
   exhaustividad y `main`.
3. `veraic check`. Desde esta etapa, `veraic run --unchecked` exige que el programa haya pasado el
   comprobador (P.5).

Criterios de salida (I.2), que son pruebas:
- E.2, E.3, E.4, E.5, E.8 y E.10 dan todos los veredictos que dicen;
- los demás ejemplos se aceptan en modo NoRefinements;
- cada código de los grupos de nombres, uso y tipos de F.5, y E-106, tiene tres pruebas de referencia;
- F-01, F-02, F-03, F-04, F-06 y F-08;
- RV-01, RV-02, RV-03, RV-04, RV-05, RV-07, RV-10, RV-12, RV-17 y RV-18;
- PT-1, PT-2, PT-3, PT-4 y DT-2.

Ten en cuenta:
- PT-4 es la prueba más importante: un programa aceptado que se detiene con E-902 es un agujero del
  sistema de tipos, y se para todo.
- El comprobador revisa la salida del elaborador. Si rechaza un término que el elaborador hizo de un
  programa correcto, es E-903 y se arregla el elaborador.
- La máquina ya recibe la huella del programa comprobado (F-09): el comprobador tiene que darla.
- E-209 lo da hoy la máquina (D-018) y pasa al comprobador.

Cómo trabajar:
- Antes de programar, propón los issues de la etapa (cada uno una capacidad completa con su prueba,
  según CONTRIBUTING.md) y espera el visto bueno.
- Las reglas duras son las de CLAUDE.md. No implementes refinamientos: son la etapa 3.
- Si la especificación y un ejemplo no coinciden, no edites el ejemplo: es un defecto de la
  especificación y se registra.
- El PR que cierra la etapa marca sus criterios en STATUS.md y actualiza el README.

Al terminar, detente e informa de los criterios de salida, uno por uno.
