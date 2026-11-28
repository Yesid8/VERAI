# Prompts de arranque para Claude Code (copiar y pegar)

## 1. VERAI, etapa 0 (Read)

Lee CLAUDE.md y después, en docs/spec/verai-5.1/: README.md, 09-implementation-contract.md
(Annex H completo), 04-grammar-and-prelude.md (Apéndices A y P) y 07-examples.md (Apéndice E).

Tu tarea es la etapa 0 (Annex I.2 de 10-stages-and-governance.md):
1. Crea el cargo workspace con la estructura exacta de H.1. Implementa verai-syntax; los demás
   crates quedan como stubs vacíos con un README de responsabilidad.
2. En verai-syntax: lexer, parser recursivo descendente, AST de superficie con spans y
   pretty-printer, exactamente según el Apéndice A, con los puntos de extensión de H.3.
3. Escribe prelude/prelude.verai con las declaraciones de P.1 y una declaración `primitive` por
   cada fila de P.3 y P.4.
4. Crea testsuite/examples/ con E.1..E.10 extraídos del Apéndice E y sus variantes REJECTED que
   sean sintácticamente válidas. Completa un corpus de al menos 100 programas.
5. Tests: punto fijo parse-print-parse sobre el corpus; test diferencial contra
   docs/spec/verai-5.1/tools/grammar_check.py (deben aceptar y rechazar lo mismo); tres tests
   golden por cada código E-101..E-106.
6. CLI: `veraic parse` y `veraic fmt`; `veraic doc-check` para el Apéndice A y F.5 (RV-06, RV-16).
7. Marca en STATUS.md cada criterio de salida que quede verde y registra cualquier ambigüedad o
   conflicto de la especificación en DECISIONS.md.

Reglas duras: las de CLAUDE.md. No implementes elaboración, tipos ni intérprete: son las etapas
1 y 2. Si la especificación y un ejemplo no coinciden, no edites el ejemplo: es un defecto de la
especificación y se registra. Al terminar, detente y reporta los criterios de salida de la etapa 0.

## 2. AURA, etapa P (piloto de sintaxis) -- puede hacerse en paralelo, sin código

Lee docs/spec/aura-3.2/README.md, 05-grammar-and-elaboration.md (Apéndice A) y 07-examples.md.

1. Escribe diez descripciones de componentes de interfaz (por ejemplo: un acordeón, un campo de
   búsqueda con resultados, un interruptor con etiqueta, un diálogo de confirmación). No uses
   ningún ejemplo del Apéndice E como descripción.
2. Para cada una, escribe el componente en AURA usando solo el README, el Apéndice A y el
   Apéndice E como referencia. Guarda cada uno en pilot/NN.aura.
3. Pasa cada archivo por el reconocedor:
   python3 docs/spec/aura-3.2/tools/grammar_check.py docs/spec/aura-3.2 pilot/NN.aura
4. Clasifica los fallos por construcción sintáctica. Para cada clase que se repita, propone una de
   tres cosas: cambiar la gramática, cambiar el texto de referencia o un ejemplo, o dejarla como
   está con la razón.
5. Escribe el informe como una entrada de DECISIONS.md (regresión R-19). No cambies la
   especificación en este paso: las propuestas las deciden los dueños del proyecto.

El piloto no es una medición y no tiene umbral. Sirve para aprender lo más barato sobre la sintaxis
antes de construir el parser.
