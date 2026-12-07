# Order of a generated reference list in a stored row

A body the platform generates from a set of references — the exchange plan
content is the measured case — is not kept in the order of the XML source.
When a tree is loaded, the platform rebuilds the list and writes it
canonically.

**Measured rule: ascending uuid.** Sorting by the first eight hex digits (the
`Data1` field) gives the same sequence, because it is the leading part of the
canonical spelling. Hex digits are compared case-insensitively: the platform
compares the value, not the text.

## The experiment

1. Take a complete XML tree whose exchange plan content holds a known set of
   items (the measured one had 42).
2. Reverse the `<Item>` elements in the source file.
3. Create an empty file infobase, `DESIGNER /LoadConfigFromFiles`, then
   `DESIGNER /DumpConfigToFiles`.
4. The dumped body is byte-equal to the original file: the reversed input
   came back in the original order, so the order is a function of the set, not
   of the source file.

The dumped order equals the ascending uuid order of the items. The same check
passes on a 1693-item list of a large production corpus.

## What it is not

A hash-table walk was the first hypothesis and was refuted on the same data:
an MSVC `std::unordered_map` bucket walk and a boost `unordered_map` walk,
both fed the input order, do not reproduce the stored sequence, while the
plain uuid sort does. Do not reintroduce a bucket walk for this list without a
new measurement.

## Where it lives

`ibcmd_metadata_blob::generated_order::sort_by_uuid` sorts the items, and
`pack_exchange_plan_content_blob_from_xml` applies it after resolving the
metadata references. Other generated lists (subsystem content, standalone
configuration content) are **not** covered by this measurement: each needs its
own experiment before the rule is reused, because the order is a property of
the specific list, not of the format as a whole.
