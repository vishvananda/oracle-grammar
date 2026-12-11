# Display templates

Display templates associate exact source bytes with one selected typed
reading. Pack builders prepare templates so game engines can render them
directly at runtime.

Given the original text, face name, source characteristics and a
`CardReading`, use `Engine::display_source`. The library runs the normal
recognizer with an optional bounded forward forest. Equal semantic values can
share a parse result while their source occurrences retain separate witnesses.
The call verifies the supplied reading against the text. Use the original
face spelling. For a native
export, `native-export display-templates OUTCOMES.jsonl DISPLAY.jsonl`
selects each reading explicitly and records attribution or a diagnostic.
It accepts the same compiled grammar table or custom vocabulary as the
exporter.

`FaceTemplate::at` selects a node with a typed path. Use
`Engine::display_source_node` to verify the whole source reading and request
attribution for one node. Its token byte ranges, attributed spans and article
links are relative to its own text. An AST path uses field names, tuple slots,
list indices and enum variant guards from the typed declarations. The first top-level ability is
`AstPath(vec![PathStep::Index(0)])`. The face template preserves all bytes,
including whitespace between tokens. In a contextual node, keep using the
original owning reading to interpret surrounding choices and references.

Colors, creature types and basic land types carry an identity and a spelling
form. At pack build `Engine::display_vocabulary` provides the spellings from
the loaded grammar and custom declarations. The original source slice is
authoritative when there is no edit. When replacing an operand, consume its
whole attributed span, preserve its case where needed and update only its
linked indefinite article. Color and subtype annotations apply to rules words.
Mana symbols and proper names retain their original spelling. A granting-object
name and a holder/source name have different roles. Runtime ability-copy and grant provenance stays
with the engine that applies text-changing effects.

For definitions without source text, `Engine::print_display_ability` takes a
typed standalone ability. `Engine::print_display_node` verifies a contextual
node in its containing face. `Engine::print_display` produces the entire
template once when multiple nested nodes are needed. The inverse uses the
current operands and a deterministic bounded candidate search, and uses
forward attribution on the successful verification pass. Budget exhaustion is
distinct from absence of a verified spelling. Dungeon rooms share one inverse
budget. Their headings and outgoing room names are protected semantic layout
fields.

Attribution reports an error when it cannot connect a recognized replaceable
word to its typed operand. A selected node needs that proof for its own text.

An implicit AST node can rely on its enclosing text. A combined printed
clause can describe multiple AST nodes with overlapping source ranges. Use
the owning clause when its abilities are still grouped. This attachment
format is versioned independently of the exhaustive typed AST enums.
