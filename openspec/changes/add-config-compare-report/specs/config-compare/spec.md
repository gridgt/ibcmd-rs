## ADDED Requirements

### Requirement: Two configurations are compared object by object

The command SHALL compare two configurations and classify every object as
changed, present only in the first configuration, present only in the second
configuration, or unchanged. An XML source tree and a `.cf` SHALL both be
accepted; a `.cf` is unpacked base-free into the same tree before comparing.

#### Scenario: Objects are added and removed

- **GIVEN** two XML trees, the second holding an object the first does not
- **WHEN** the command compares them
- **THEN** the report lists that object as present only in the second configuration
- **AND** the first configuration's own objects are not reported

#### Scenario: A `.cf` and its XML export give the same report

- **GIVEN** two `.cf` files and their base-free XML exports
- **WHEN** both pairs are compared
- **THEN** the two reports are identical

### Requirement: The text report is the platform's `/CompareCfg` form

The `txt` report SHALL be byte-identical to the report the platform writes for
the same pair with the same report type.

#### Scenario: A property changes, Full report

- **GIVEN** two configurations whose only difference is one property value
- **WHEN** the `Full` report is rendered
- **THEN** the object is marked changed and the property carries the first and
  the second value in the platform's blocks

#### Scenario: A property changes, Brief report

- **WHEN** the `Brief` report is rendered for the same pair
- **THEN** the property is one line, `- <property> - Изменено`, with no values

#### Scenario: A nested object changes

- **GIVEN** a tabular section that gained an attribute
- **WHEN** the report is rendered
- **THEN** the object and the tabular section are marked changed
- **AND** the attribute's line carries the full path with the kind at every
  level, `Справочник.X.ТабличнаяЧасть.Y.Реквизит.Z`

#### Scenario: A property exists on one side only

- **GIVEN** a property element that only the second configuration declares
- **WHEN** the `Full` report is rendered
- **THEN** the property is reported as differing, with an empty value on the
  first side

#### Scenario: Nothing differs

- **GIVEN** two identical configurations
- **WHEN** the report is rendered
- **THEN** the file contains only the legend, with no configuration line

#### Scenario: Only the object order differs

- **GIVEN** two configurations with the same objects in a different roster order
- **WHEN** the `Full` report is rendered
- **THEN** each moved object carries a `^` order line without the `- ` separator
- **AND** neither the root nor the objects carry a marker

### Requirement: Report language is data

No legend line, kind name, property name or value block label SHALL be a
constant in the writer. The labels and texts SHALL be supplied as parameters,
so another language is another set.

#### Scenario: Another language set

- **GIVEN** a `Labels`/`Texts` pair for another language
- **WHEN** the report is rendered
- **THEN** every human-readable string comes from that pair, and only the
  structural markers (`***`, `-->`, `<--`, `^`) stay unchanged

### Requirement: The JSON report carries the same tree

The `json` report SHALL contain the same objects, statuses, properties and
values as the text report.

#### Scenario: The two formats agree

- **GIVEN** a compared pair
- **WHEN** both reports are produced
- **THEN** every object and property of the text report appears in the JSON with
  the same status
