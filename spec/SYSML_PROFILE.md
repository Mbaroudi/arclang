# Arcadia in SysML v2: the profile ArcLang reads and writes

ArcLang exchanges models with SysML v2 through the element listing of the
Systems Modeling API (JSON records: `@type`, `@id`, names, relationships).
The textual notation is read into that listing first, by a complete reader
of KerML and SysML v2 (`src/compiler/sysml_parser`, after the OMG grammars
SysML.xtext and KerMLExpressions.xtext). This page fixes how an Arcadia
model is said in SysML v2 so that it comes back whole, and how a SysML v2
model written without Arcadia in mind is read.

Status: the import (`arclang import -f sysml`) reads any `.sysml` text and
any API listing; the export (`arclang export -f sys-ml`) writes the profile
below. Every example round-trips whole (`tests/sysml_round_trip.rs`), and
the 95 examples of the OMG pilot import and compile
(`tests/sysml_parser_corpus.rs`).

## Elements are usages

The structure of a SysML model is its usages: `part engine : Engine` is
the component, `Engine` its type. So an ArcLang element is a SysML
**usage** (`part`, `action`, `port`, `requirement`, `use case`, `state`...),
written where it sits (in its level package, in its parent part), carrying
its short name, name, documentation and attributes. An ArcLang `type` is a
SysML **definition**; an element `is:` its definition when it has one. A
plain ArcLang model, which declares no types, exports as usages alone: no
definition is invented for it.

Reading models written the other way round: a definition used once by an
anonymous usage (`part def <'X'> X { ... } part p_X : X;`) is one element,
identified by the definition; a definition used nowhere is an element of
its own; a definition used several times becomes a `type`, its usages the
elements.

ArcLang `type`s are written in a package `Types` as abstract definitions
(`abstract part def ECU`, `abstract action def 'Periodic task'`, `abstract
connection def 'CAN FD bus'`), `type X extends Y` as `:> Y`; their default
attributes are `attribute k : T default = v;` and the attributes instances
must provide are said in the documentation: `doc /* instances must provide:
wcet, latency */`. An abstract definition, or any definition of a package
named `Types`, is read as a type whatever its use; an element `is:` it
through its typing (`: Types::ECU`), and redefines a default with
`attribute :>> period = 33 [ms];`.

## Identity and names

| ArcLang | SysML v2 |
|---|---|
| `id:` | short name: `part <'LC-001'> ...`. Every written element has one; an element whose id is its name is written by its name alone. Ports too: `in port <'0ad613f5'> 'CP 3' : ...`, `in item <'...'> name` for a function port. |
| name | declared name, as written, quoted when it is not an identifier: `'Radar Sensor'`. |
| two elements of one name in a namespace | SysML v2 wants the owned members of a namespace to have distinct names. The first keeps its name; each next one with an id of its own is followed by it: `#Capability use case <'CAP-W'> 'Withdraw a link (CAP-W)'`. The import takes ` (<short name>)` off a name, so it comes back as written. Levels (packages), referred to by name, are never renamed. |
| an exchange of the first syntax (`connection "LC-3" -> "LC-2"`) | its id is the name of its source end: it is written without it, `connection connect 'LC-3' to 'LC-2'`. |
| a type of the model named like a scalar (`String`, `Real`, `Integer`, `Boolean`, `Natural`) | the library's is written qualified, `: ScalarValues::String`, so that no typing names the model's type by mistake. |
| an element named like a marker of the profile (a level `LA`, a class `Class`) | its name would hide the marker (`#LA package LA` names the package): the marker is written qualified, `#ArcadiaProfile::LA package LA`, `#ArcadiaProfile::Class item def <'CL-POS'> Class`. The other markers keep their short form. |
| a control node (fork, join, decision, merge) | a succession names it by its name: SysML v2 tools resolve the end of a succession by name, not by short name. An ITERATE that branches is a `#Iterate decide`: a merge has one way out. |
| `description:` | `doc /* ... */` of the element. |
| other attributes | `attribute key : Type = value;` typed by the metamodel (quantities with their ISQ type and unit: `30 [ms]`, else `String`, `Integer`, `Real`, `Boolean`). List attributes are lists: `attribute phases : String [*] = ("takeoff", "cruise");`, never a joined string. |
| references (`involves:`, `realizes:`, `allocated_functions:`...) | relationships (below), never text attributes. |

## Levels

An Arcadia level is a package carrying the level's metadata:

```sysml
package 'Operational Analysis' { #OA ... }
package 'System Analysis'      { #SA ... }
package 'Logical Architecture' { #LA ... }
package 'Physical Architecture'{ #PA ... }
package 'EPBS'                 { #EPBS ... }
```

The metadata definitions live in a library package the export writes once
(`ArcadiaProfile`): `metadata def OA; metadata def SA; metadata def LA;
metadata def PA; metadata def EPBS;` and the kinds below. An element may
carry a level metadata itself (`#LA part def ...`) when it is not in a level
package, or an `Arcadia` metadata with a `level` attribute
(`@Arcadia { level = "la"; }`).

Reading a model without level metadata: a package whose name contains
`operational`, `system`, `logical`, `physical`, `epbs` or `product` gives the
level; otherwise actions are system functions and parts logical components.

## Kinds

SysML says most Arcadia kinds by itself; metadata names the rest.

| Arcadia | SysML v2 | Metadata when SysML cannot tell |
|---|---|---|
| operational entity / actor | `part` in OA | `#Entity`, `#Actor` |
| system component / actor | `part` in SA | `#Actor` |
| logical component | `part` in LA, nested components as nested `part`s | `#Actor` for an actor |
| physical node / behavior / hardware component | `part` in PA; behaviors and hardware nested in the node | `#Node`, `#Behavior`, `#Hardware` |
| function / activity | `action` of the level, or `perform action` declared in the part that performs it; `in`/`out` item parameters are the ports | |
| functional chain / process | `action` whose steps are `action`s referencing (`:>`) the functions, with `then` successions; exchanges it involves by `#involves dependency`; control nodes `fork`/`join` (and), `decide`/`merge` (or), `#Iterate merge`; sequence links as identified `succession <'id'> first a then b { attribute condition : String = "..."; }` | `#Chain` |
| physical path | `part` involving its links by `#involves dependency` | `#Path` |
| component port | `port` usage, direction by `in`/`out` on its port def or `~` conjugation | |
| physical port | `port` without direction | `#PhysicalPort` |
| functional exchange / interaction | `flow` between the ports (item parameters) of two actions, carrying its exchange items; an interaction between two entities as a `connection` with `#exchange_item dependency` to its item | `#Interaction` on that connection (without it, a communication mean) |
| component exchange / communication mean / physical exchange | `connection` (or `interface`) between the ports of two parts (`'LC-1'.port`), or between the parts themselves when the exchange has no ports | |
| logical interface | `connection` between two logical components | `#Interface` |
| physical link | `connection` between two nodes or their physical ports | `#Link` |
| exchange item | `item def`; its elements as `element_<type>` features; the parameters of an operation as directed features (`in`, `out`, `inout`; RETURN and EXCEPTION are `out` with a marker), with their multiplicity | `#ExchangeItem` when it has attributes; `#Return`, `#Exception` on a parameter |
| class | `item def` with attributes; `extends` by specialization | `#Class` |
| association | `connection def` whose `end`s are the two classes, with `role`, `kind` and `multiplicity` attributes | `#Association` |
| data type / enumeration | `attribute def` / `enum def`; a data type's `base` and `unit` as its attributes | |
| ArcLang `type` | `part def` / `action def`, its ports and attributes; `type X extends Y` by specialization | |
| requirement | `requirement` with `doc` and attributes; its subject as `subject default = <element>;` (a bound subject cannot also be satisfied by another element); the configurations it applies to by `#applies_to dependency` | `#Named` when it is written by its name with an `id` (`#Named requirement <'REQ-1'> 'Hover endurance'`) |
| stakeholder | `part def` in the requirements | `#Stakeholder` |
| organization | `part` at the top of the model, what it is part of as a `#parent dependency` | `#Organization` |
| document | `part` at the top of the model, its reference, version and link as attributes | `#Document` |
| risk | `part` at the top of the model, what mitigates it by `#mitigated_by dependency` | `#Risk` |
| resource | `part` at the top of the model; what consumes and produces it as attributes of the functions | `#Resource` |
| hazard | `requirement` | `#Hazard` |
| mission / capability / operational capability / capability realization | `use case def` of the level | `#Mission`, `#Capability` |
| state machine | `state def` exhibited by the part or action it belongs to; `state`/`mode` usages, `transition` with `accept`/`if`/`do`. What the machine computes is text ArcLang reads back: `attribute variables : String [*]`, `attribute equations : String [*]`, a transition's `guard`, `action` and `timing`, a state's `entry`/`exit` actions and what it `realizes`. A block that only computes is a `state def` without states | `#Mode` on a mode |
| regions of a machine or state | `state X parallel { ... }`, each region a nested state with its own `entry; then <initial>;`. A transition the model writes beside the regions is written in the region it leaves, both ends named from the machine (SysML allows no transition in a parallel state) | `#Region` on a region; `@Beside;` in the body of such a transition |
| scenario | `occurrence` with one `ref part` per lifeline (`:>` the element), `event occurrence`s and `flow` messages between them (fragments as `loop`/`alt`... occurrences) | |
| state invariant of a scenario | in the lifeline: `state 'id' :> '<machine>'.'<state>' { attribute start : Integer = n; attribute endAt : Integer = m; }` (`action` for a function; no `endAt` for an instant — `end` is a reserved word; indexes into the scenario's messages) | `#Invariant` |
| test case | `verification def` with `objective { verify requirement }`; its `execute:` block and its `expects` as text attributes | |
| `io_binding`, `twin`, `rule`, `correspondence` | SysML has no notion of them: a `part` of a package `Extensions`, everything the declaration says as attributes (a block as its ArcLang text) | `#IoBinding`, `#Twin`, `#Rule`, `#Correspondence` |
| constraint | `assert constraint <'CST-1'> 'Name' { <expression> }` over the attributes of elements by feature chain (`'SA'::'SF-1'.wcet`), quantities as `50 [ms]`; `sum(chain, attr)` as `NumericalFunctions::sum((a.attr, b.attr, ...))` over the chain's steps, `count(chain)` as `SequenceFunctions::size((...))`, `max`/`min` as `DataFunctions::max(...)` over them (read back as the aggregate over the chain, or the path, whose members they are) | |
| trace | `satisfy`, `allocate`, `dependency` marked by the trace kind (`#realizes`, `#refines`, `#implements`, `#verifies`, `#validates`, or any `trace_type`) | `#Trace` on a dependency whose kind is also a reference key (`realizes`, `includes`...): without it the import reads the dependency as the source's attribute (`realizes: ...`). What the trace says besides its ends (`rationale`, `reviewed`) in the body of its statement: `satisfy R by E { @Trace { rationale = "..."; } }` |
| deployment | `allocate` of a logical component to a node | |
| diagram | `metadata` on the level package: `@Diagram { view; shows }` (not yet) | |
| table (`table` declaration) | `view <'id'> 'Name' { attribute table : String = "requirements_coverage"; attribute scope : String = "SA"; attribute columns : String = "id, text"; ... render Views::asElementTable; }`: a view rendered as an element table (the standard `Views::asElementTable` rendering), its kind and parameters as attributes, lists comma separated. What the table shows is not written: it is computed from the model, after the import as before. A view without `attribute table` is a diagram, not a table. | |

### Relations between elements

A reference attribute (`involves`, `realizes`, `parent`, `allocated_component`...)
and a trace are written as a dependency without a name, marked by its kind:
`#involves dependency from 'OC-1' to 'OA-1';`, `#Trace #realizes dependency from A to B;`.
Each kind the model uses is a metadata definition of `ArcadiaProfile`. A name would
make two dependencies of one kind in a package a name conflict (SysML v2 requires
the owned members of a namespace to have distinct names). The import still reads
a dependency named after its kind (`dependency involves from A to B;`), as earlier
exports wrote it.

## What the import does with a SysML model

- Elements are the structural usages (parts, actions) and the definitions
  used nowhere; a usage nested in a part is its child (a behavior on a
  node, a performed function); a step of a chain, a lifeline of a scenario
  or the subject of a requirement only refers to one.
- A usage's level is stated on it or its packages, else its parent's, else
  the default of its kind.
- Library elements (`isLibraryElement`) are not written.
- Connectors are read by their ends: `source`/`target`, `client`/`supplier`,
  `relatedFeature`, or ArcLang's own `arclang:sourceFeature` (the port or
  nested function an end lands on) and `arclang:sourceElement`. An end that
  is a port becomes `Owner.port`; a chain's steps and a scenario's lifelines
  may reach a function through its component (`'LC-1'.'LF-1'`).
- A text attribute under a reference key (`involves`, `realizes`...) is left
  out and counted: a relationship is expected.
- An attribute value that is an expression is read when ArcLang can say
  it: a quantity (`30 [ms]` -> `30 ms`, units by their SysML name), a list,
  a number. A constraint whose expression ArcLang cannot say (another
  function, an operator it lacks) is left out and said in the notes.
- A trace or allocation that lands on a port needs the port's id (its
  short name): without one it is left out.
- The written model must compile; else the import fails and keeps the text
  as `<output>.rejected.arc`.
