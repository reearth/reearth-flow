# Embedded schema notices

`reearth-flow-citygml` embeds these XML Schema documents so the CityGML Writer
can read CityGML's content rules at runtime without network access. Each is
unmodified from its source, listed with its URL in `MANIFEST.tsv`.

## OGC: CityGML 2.0 and GML 3.1.1 (`schemas.opengis.net/`)

Every file under `schemas.opengis.net/` carries the statement below, except the
SMIL copies under `schemas.opengis.net/gml/3.1.1/smil/` (W3C, next section) and
the xAL 2.0 copy `schemas.opengis.net/citygml/xAL/xAL.xsd` (OASIS, see below):

> Copyright (c) Open Geospatial Consortium.
> To obtain additional rights of use, visit http://www.opengeospatial.org/legal/ .

The year varies by file; each file's own header is authoritative.

## OGC: CityGML 3.0, GML 3.2.1 and ISO 19139 (`schemas.opengis.net/`)

The CityGML 3.0 modules (`citygml/3.0/` and `citygml/<module>/3.0/`), the GML 3.2.1
files (`gml/3.2.1/`), the ISO 19139 files (`iso/19139/`) and the OGC copy of xAL 3
(`citygml/xAL/3.0/`) are published by the Open Geospatial Consortium. Where a file
carries a statement it is the one above, and each file's own header is authoritative.
The xAL 3 files carry an OASIS statement instead, given in the xAL section below.

## W3C: SMIL 2.0 (`schemas.opengis.net/gml/3.1.1/smil/`)

`smil20.xsd` and `smil20-language.xsd` carry the statement:

> Copyright: 1998-2001 W3C (MIT, INRIA, Keio), All Rights Reserved.

## OASIS: xAL 2.0 and 3 (`docs.oasis-open.org/`, and the copies at `schemas.opengis.net/citygml/xAL/`)

Both `docs.oasis-open.org/election/external/xAL.xsd` and
`schemas.opengis.net/citygml/xAL/xAL.xsd` carry the statement:

> Copyright(c) 2000, OASIS. All Rights Reserved [http://www.oasis-open.org]

The three files under `schemas.opengis.net/citygml/xAL/3.0/` carry a statement of their own:

> Copyright: 2007-09, OASIS, http://www.oasis-open.org

## W3C: XLink and XML (`www.w3.org/`)

The files under `www.w3.org/` carry no licence statement. They are published by the W3C at the
URLs in `MANIFEST.tsv`.
