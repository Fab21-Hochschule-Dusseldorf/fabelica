# fabelica code export exception

Additional permission under section 7 of the GNU Affero General Public License, version 3.

fabelica is licensed under the GNU Affero General Public License, version 3 or (at your option) any later version ([LICENSE](LICENSE)). Its copyright holder gives you the following permission in addition to that license's terms.

## The permission

*Exported code* is what fabelica's code export writes from a model: C, IEC 61131-3 Structured Text, PLCopen XML, and the notes written beside them.

Exported code contains parts of fabelica: the text of those classes of the Fabelica Modelica library that the model uses, translated into the exported language, and the helper code and comments that the export adds.

You may use, copy, modify and distribute exported code, as source or compiled, alone or as part of other software, under terms of your choice. The GNU Affero General Public License does not apply to exported code by reason of the parts of fabelica it contains.

## What it does not cover

- fabelica itself, its source code, and the Fabelica library as Modelica text: they remain under the GNU Affero General Public License, also where a program includes them.
- Parts of exported code that come from others, which keep their own terms: the code of rumoca's embedded C target, the helper files `rumoca_galec_kernels.h` and `.c` among it (Apache-2.0), and what is translated from classes of the Modelica Standard Library that a model uses (BSD-3-Clause).
- The model the code is exported from: it is its author's.

Exported code comes without warranty of any kind, as fabelica does (sections 15 and 16 of the license).

## Modified versions

If you convey a modified version of fabelica, you may keep this permission for the code your version exports, or remove it from your version, as section 7 of the license provides.
