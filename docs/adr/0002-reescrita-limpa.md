# 0002. Reescrita limpa, sem código do Home io

**Status:** aceita, 10/12/2026.

**Contexto.** O Lucas quer um sistema próprio, inspirado no Home io e no CasaOS/ZimaOS, sem a licença AGPL-3.0 do Home io. Código traduzido ou adaptado do Home io seria obra derivada e herdaria a AGPL.

**Decisão.** Nada do Home io entra aqui: nem código, nem CSS, nem textos de interface, traduções, ícones ou testes. Para cada recurso, escreve-se primeiro uma descrição de comportamento com palavras próprias em `docs/features/<recurso>.md`, e a implementação parte dela. CasaOS (Apache-2.0) pode ser reaproveitado com aviso. Os créditos ficam em `CREDITS.md`.

**Consequências.** A interface também é escrita do zero. Ideias, fluxos e nomes de recursos podem ser os mesmos; a expressão (código, estilo, texto) não. Isto não é aconselhamento jurídico.
