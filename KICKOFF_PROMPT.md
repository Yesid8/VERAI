# Prompt de arranque para Claude Code (copiar y pegar)

Los prompts de la etapa 0 de VERAI y del piloto de sintaxis de AURA ya se cumplieron; están en el
historial de git. Este es el de la etapa siguiente, sacado del Anexo I.2 de VERAI 5.1.

## VERAI, etapa 1 (Run)

Lee CLAUDE.md, CONTRIBUTING.md y STATUS.md. Después, en docs/spec/verai-5.1/ y en el orden de H.0:
README.md, 09-implementation-contract.md (H.1, H.2, H.4, H.5, H.8 y H.9), 04-grammar-and-prelude.md
(A.7 y el Apéndice P), 05-semantics.md (Apéndice B completo) y 01-core-calculus.md (2.1).

Tu tarea es la etapa 1: un intérprete. Nada se comprueba todavía de forma estática.

Se construye (I.2):
1. verai-core: el AST del núcleo de 2.1 y H.2 (forma A-normal), con sustitución e impresión.
2. verai-elab sin sus pasos dirigidos por tipos: resolución de nombres, eliminación de azúcar,
   A-normalización y compilación de patrones. El azúcar de registros y la inferencia de
   instanciaciones esperan a la etapa 2; las instanciaciones, que se borran, se descartan.
3. verai-eval: la máquina completa del Apéndice B, siempre con la semántica instrumentada de B.4, las
   primitivas del Apéndice P y la interfaz de host de H.5.
4. `veraic run --unchecked` (P.5), con el punto de entrada solo para pruebas que ejecuta un término
   del núcleo hecho a mano (H.5).

Criterios de salida (I.2), que son pruebas:
- `runCounter` de E.2 da 2;
- `allSums` de E.4 da la lista que dice el ejemplo;
- E.10 imprime su línea;
- con dos manejadores anidados del mismo efecto, el de dentro atiende la operación (la mitad de F-06
  que es de evaluación);
- un término hecho a mano que cierra un archivo dos veces se detiene con E-902, y la división por
  cero con E-904;
- F-09: el término que se evalúa es el mismo que se entregó, comprobado por hash.

Ten en cuenta:
- prelude/prelude.verai solo tiene las declaraciones de P.1. P.1 pide además una `primitive` por cada
  fila de P.3 y P.4: faltan, y esta etapa las necesita.
- Los demás ejemplos pueden ejecutarse sin que nadie haya comprobado sus tipos: un veredicto
  "ACCEPTED" o "REJECTED" no se comprueba hasta la etapa 2.

Cómo trabajar:
- Antes de programar, propón los issues de la etapa (cada uno una capacidad completa con su prueba,
  según CONTRIBUTING.md) y espera el visto bueno.
- Las reglas duras son las de CLAUDE.md. No implementes tipos, efectos ni refinamientos: son las
  etapas 2 y 3.
- Si la especificación y un ejemplo no coinciden, no edites el ejemplo: es un defecto de la
  especificación y se registra.
- El PR que cierra la etapa marca sus criterios en STATUS.md y actualiza el README.

Al terminar, detente e informa de los criterios de salida, uno por uno.
