//! Glyph host resolution, keyed data bindings, placement and child scopes.

use super::*;

impl Analyzer<'_> {
    /// Resolve a glyph mark call site (spec §14.27): bind the declaration's
    /// `data`/`key`/`scales`, validate the call-site viewport props, and analyze
    /// the glyph's child spaces against the host row context.
    pub(super) fn glyph_call(
        &mut self,
        call: &GeometryCall,
        _host_table: &ActiveTable,
        derived_out: &mut Vec<DeriveIr>,
    ) -> Option<GlyphCallIr> {
        const MAX_GLYPH_DEPTH: usize = 8;
        let span = node_span(call.syntax());
        let glyph_name = call.name().unwrap_or_default();
        let glyph = self.glyphs.get(&glyph_name).cloned()?;

        if self.glyph_stack.contains(&glyph_name) {
            self.diag(Diagnostic::error(
                codes::E2210,
                format!("glyph `{glyph_name}` invokes itself recursively"),
                span,
            ));
            return None;
        }
        if self.glyph_stack.len() >= MAX_GLYPH_DEPTH {
            self.diag(Diagnostic::error(
                codes::E2209,
                format!("glyph nesting exceeds the maximum depth of {MAX_GLYPH_DEPTH}"),
                span,
            ));
            return None;
        }

        // --- Declaration arguments: data, key, scales (spec §7.11) ---
        let mut data_ref = None;
        let mut child_table = None;
        let mut key_arg = None;
        let mut scale_policy = GlyphScalePolicyIr::Shared;
        for arg in &glyph.args() {
            let Some(key) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            match key.as_str() {
                "data" => {
                    if let Some((data, table)) = self.glyph_data_ref(arg) {
                        data_ref = Some(data);
                        child_table = Some(table);
                    }
                }
                "key" => key_arg = Some(arg.clone()),
                "scales" => {
                    if let Some(value) = self.glyph_string_arg(arg, "`scales`") {
                        match value.as_str() {
                            "shared" => scale_policy = GlyphScalePolicyIr::Shared,
                            "local" => scale_policy = GlyphScalePolicyIr::Local,
                            _ => self.diag(Diagnostic::error(
                                codes::E2201,
                                "`scales` must be \"shared\" or \"local\"",
                                key_span,
                            )),
                        }
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E2201,
                    format!("unsupported glyph declaration argument `{key}`"),
                    key_span,
                )),
            }
        }

        let Some(data_ref) = data_ref else {
            self.diag(Diagnostic::error(
                codes::E2202,
                format!(
                    "glyph `{glyph_name}` requires `data:` naming a chart table or derived table"
                ),
                glyph.name_span().unwrap_or(span),
            ));
            return None;
        };
        let child_table = child_table.unwrap_or_else(ActiveTable::empty);

        let key = match key_arg {
            Some(arg) => self.glyph_key(&arg, &child_table),
            None => {
                self.diag(Diagnostic::error(
                    codes::E2203,
                    format!("glyph `{glyph_name}` requires a `key:`"),
                    glyph.name_span().unwrap_or(span),
                ));
                Vec::new()
            }
        };

        // --- Call-site viewport props (spec §14.27) ---
        let mut width = None;
        let mut height = None;
        let mut size_column = None;
        let mut area = false;
        let mut clip = GlyphClipIr::Rect;
        let mut padding = 2.0;
        let mut placement = GlyphPlacementIr::Position;
        let mut dx = 0.0;
        let mut dy = 0.0;
        let mut legend = true;
        for arg in &call.args() {
            let Some(key) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            match key.as_str() {
                "width" => width = self.glyph_number_arg(arg, "`width`"),
                "height" => height = self.glyph_number_arg(arg, "`height`"),
                "area" | "size" => match arg.value() {
                    Some(ValueExpr::Algebra(AlgebraExpr::Name(name)))
                        if name.qualifier().is_none() =>
                    {
                        if size_column.is_some() {
                            self.diag(Diagnostic::error(
                                codes::E2206,
                                "choose one glyph size or area mapping",
                                key_span,
                            ));
                        }
                        area = key == "area";
                        let c = self.resolve_column(&name, _host_table);
                        if area
                            && !matches!(
                                c.dtype,
                                DataType::Integer | DataType::Float | DataType::Unknown
                            )
                        {
                            self.diag(Diagnostic::error(
                                codes::E2206,
                                "area requires a numeric host column",
                                key_span,
                            ));
                        }
                        size_column = Some(c);
                    }
                    Some(value) => self.diag(Diagnostic::error(
                        codes::E2206,
                        format!("`{key}` expects a host-table column"),
                        node_span(value.syntax()),
                    )),
                    None => {}
                },
                "clip" => match arg.value() {
                    Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::String) => {
                        match string_value(&lit.text().unwrap_or_default()).as_str() {
                            "rect" => clip = GlyphClipIr::Rect,
                            "circle" => clip = GlyphClipIr::Circle,
                            other => self.diag(Diagnostic::error(
                                codes::E2201,
                                format!(
                                    "`clip` must be \"rect\", \"circle\", or false, not {other:?}"
                                ),
                                node_span(lit.syntax()),
                            )),
                        }
                    }
                    Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::Bool) => {
                        if lit.text().as_deref() == Some("false") {
                            clip = GlyphClipIr::None;
                        } else {
                            self.diag(Diagnostic::error(
                                codes::E2201,
                                "`clip` must be \"rect\", \"circle\", or false",
                                node_span(lit.syntax()),
                            ));
                        }
                    }
                    Some(value) => self.diag(Diagnostic::error(
                        codes::E2201,
                        "`clip` must be \"rect\", \"circle\", or false",
                        node_span(value.syntax()),
                    )),
                    None => {}
                },
                "padding" => {
                    if let Some(value) = self.glyph_number_arg(arg, "`padding`") {
                        padding = value.max(0.0);
                    }
                }
                "at" => {
                    if let Some(value) = self.glyph_string_arg(arg, "`at`") {
                        match value.as_str() {
                            "position" => placement = GlyphPlacementIr::Position,
                            "mark-center" => placement = GlyphPlacementIr::MarkCenter,
                            "centroid" => placement = GlyphPlacementIr::Centroid,
                            _ => self.diag(Diagnostic::error(
                                codes::E2205,
                                "`at` must be \"position\", \"mark-center\", or \"centroid\"",
                                key_span,
                            )),
                        }
                    }
                }
                "dx" => {
                    if let Some(value) = self.glyph_number_arg(arg, "`dx`") {
                        dx = value;
                    }
                }
                "dy" => {
                    if let Some(value) = self.glyph_number_arg(arg, "`dy`") {
                        dy = value;
                    }
                }
                "legend" => {
                    if let Some(value) = self.glyph_bool_arg(arg, "`legend`") {
                        legend = value;
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E2201,
                    format!("unsupported glyph argument `{key}`"),
                    key_span,
                )),
            }
        }

        if (width.is_some() || height.is_some()) && size_column.is_some() {
            self.diag(Diagnostic::error(
                codes::E2206,
                "a glyph mark cannot combine mapped size or area with fixed dimensions",
                span,
            ));
        }
        let size = match size_column {
            Some(column) if area => GlyphSizeIr::Area { column },
            Some(column) => GlyphSizeIr::Mapped {
                column,
                min: 12.0,
                max: 48.0,
            },
            None => {
                let w = width.unwrap_or(32.0).max(0.0);
                let h = height.unwrap_or(w).max(0.0);
                GlyphSizeIr::Fixed {
                    width: w,
                    height: h,
                }
            }
        };

        // --- Glyph body: inherited defaults + child spaces (spec §7.11) ---
        let mut glyph_theme: Option<ThemeIr> = None;
        let mut glyph_guides = GuideOverridesIr::default();
        let mut glyph_scales = Vec::new();
        let glyph_lets = glyph
            .items()
            .into_iter()
            .filter_map(|item| match item {
                GlyphItem::Let(decl) => Some(decl),
                _ => None,
            })
            .collect::<Vec<_>>();
        for item in glyph.items() {
            match item {
                GlyphItem::Theme(decl) => {
                    if let Some(theme) = self.theme_decl(&decl) {
                        glyph_theme = Some(theme);
                    }
                }
                GlyphItem::Scale(decl) => {
                    if let Some(scale) = self.scale_decl(
                        &decl,
                        if decl
                            .args()
                            .iter()
                            .any(|a| a.key().as_deref() == Some("area"))
                        {
                            _host_table
                        } else {
                            &child_table
                        },
                    ) {
                        glyph_scales.push(scale);
                    }
                }
                GlyphItem::Guide(decl) => self.guide_decl(&decl, &mut glyph_guides),
                GlyphItem::Space(_) | GlyphItem::Let(_) | GlyphItem::Error(_) => {}
            }
        }

        let previous_space_vars = self.space_vars.clone();
        let mut glyph_scope_vars = previous_space_vars.clone();
        glyph_scope_vars.extend(self.collect_let_decls(&glyph_lets));
        self.space_vars = glyph_scope_vars;
        self.glyph_stack.push(glyph_name.clone());

        let mut child_spaces = Vec::new();
        for item in glyph.items() {
            if let GlyphItem::Space(space) = item {
                let mut analysis = self.space_with_default(
                    &space,
                    Some((data_ref.clone(), child_table.clone())),
                    &glyph_scales,
                );
                for derive in &mut analysis.derived {
                    if (derive.data == data_ref
                        || self.observations.iter().any(|o| {
                            o.source == data_ref
                                && derive.data == SpaceDataRef::Derived(o.name.clone())
                        }))
                        && derive.scope == StatScopeIr::Space
                        && analysis.spaces.iter().any(
                            |s| matches!(&s.data, SpaceDataRef::Derived(n) if n == &derive.name),
                        )
                    {
                        derive.scope = StatScopeIr::Glyph {
                            keys: key.iter().map(|k| k.child.clone()).collect(),
                            scales: scale_policy,
                        };
                    }
                }
                derived_out.extend(analysis.derived);
                for child in &mut analysis.spaces {
                    if child.theme.is_none() {
                        child.theme = glyph_theme.clone();
                    }
                    child.guides = glyph_guides.merge_with(&child.guides);
                    if !glyph_scales.is_empty() {
                        let mut scales = glyph_scales.clone();
                        scales.extend(child.scales.clone());
                        child.scales = scales;
                    }
                }
                child_spaces.extend(analysis.spaces);
            }
        }
        self.glyph_stack.pop();
        self.space_vars = previous_space_vars;
        if child_spaces.is_empty() {
            self.diag(Diagnostic::warning(
                codes::W2001,
                format!("glyph `{glyph_name}` contains no child Space"),
                span,
            ));
        }

        Some(GlyphCallIr {
            glyph_name,
            data: data_ref,
            key,
            size,
            scale_policy,
            guides: false,
            clip,
            padding,
            placement,
            dx,
            dy,
            legend,
            body_scales: glyph_scales,
            child_spaces,
            span,
        })
    }

    fn glyph_data_ref(&mut self, arg: &Arg) -> Option<(SpaceDataRef, ActiveTable)> {
        match arg.value() {
            Some(ValueExpr::Algebra(AlgebraExpr::Name(name))) if name.qualifier().is_none() => {
                let table_name = name.name().unwrap_or_default();
                if let Some(schema) = self.derived.get(&table_name) {
                    return Some((
                        SpaceDataRef::Derived(table_name),
                        ActiveTable::from_ir(schema),
                    ));
                }
                if self.table_names.contains(&table_name) {
                    let table = self.table_active(&table_name);
                    return Some((SpaceDataRef::Table(table_name), table));
                }
                self.diag(Diagnostic::error(
                    codes::E2202,
                    format!("unknown glyph data table `{table_name}`"),
                    node_span(name.syntax()),
                ));
                None
            }
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E2202,
                    "`data:` must name a chart table or derived table",
                    node_span(value.syntax()),
                ));
                None
            }
            None => None,
        }
    }

    fn glyph_key(&mut self, arg: &Arg, child_table: &ActiveTable) -> Vec<GlyphKeyIr> {
        let Some(value) = arg.value() else {
            return Vec::new();
        };
        match value {
            ValueExpr::Algebra(AlgebraExpr::Name(name)) if name.qualifier().is_none() => self
                .glyph_bare_key(&name, child_table)
                .into_iter()
                .collect(),
            ValueExpr::Array(array) => {
                let mut keys = Vec::new();
                for item in array.values() {
                    match item {
                        ValueExpr::Algebra(AlgebraExpr::Name(name))
                            if name.qualifier().is_none() =>
                        {
                            if let Some(key) = self.glyph_bare_key(&name, child_table) {
                                keys.push(key);
                            }
                        }
                        other => self.diag(Diagnostic::error(
                            codes::E2203,
                            "glyph key list entries must be bare column names",
                            node_span(other.syntax()),
                        )),
                    }
                }
                keys
            }
            ValueExpr::Map(map) => {
                let mut keys = Vec::new();
                for entry in map.entries() {
                    let span = node_span(entry.syntax());
                    let (Some(child_expr), Some(host_expr)) = (entry.key(), entry.value()) else {
                        continue;
                    };
                    let Some(child) = self.glyph_child_key_column(&child_expr, child_table) else {
                        continue;
                    };
                    let Some(host) = self.glyph_host_ref(&host_expr) else {
                        continue;
                    };
                    if !match_types_compatible(child.dtype, host.column().dtype) {
                        self.diag(Diagnostic::error(
                            codes::E2205,
                            format!(
                                "glyph key compares `{}` ({:?}) with `{}` ({:?})",
                                child.name,
                                child.dtype,
                                host.column().name,
                                host.column().dtype
                            ),
                            span,
                        ));
                    }
                    keys.push(GlyphKeyIr { child, host, span });
                }
                keys
            }
            other => {
                self.diag(Diagnostic::error(
                    codes::E2203,
                    "`key:` must be a column name or a list of columns",
                    node_span(other.syntax()),
                ));
                Vec::new()
            }
        }
    }

    fn glyph_bare_key(
        &mut self,
        name: &AlgebraName,
        child_table: &ActiveTable,
    ) -> Option<GlyphKeyIr> {
        let span = name
            .ident_span()
            .unwrap_or_else(|| node_span(name.syntax()));
        let col_name = name.name().unwrap_or_default();
        let child = self.resolve_column(name, child_table);
        let host = self.resolve_host_column(&col_name, span, 0)?;
        if !match_types_compatible(child.dtype, host.dtype) {
            self.diag(Diagnostic::error(
                codes::E2205,
                format!(
                    "glyph key `{}` ({:?}) is incompatible with host column ({:?})",
                    col_name, child.dtype, host.dtype
                ),
                span,
            ));
        }
        Some(GlyphKeyIr {
            child,
            host: GlyphHostRefIr::Current(host),
            span,
        })
    }

    fn glyph_child_key_column(
        &mut self,
        value: &ValueExpr,
        child_table: &ActiveTable,
    ) -> Option<ColumnRef> {
        match value {
            ValueExpr::Algebra(AlgebraExpr::Name(name)) if name.qualifier().is_none() => {
                Some(self.resolve_column(name, child_table))
            }
            _ => {
                self.diag(Diagnostic::error(
                    codes::E2203,
                    "left side of a glyph key must be a child-table column",
                    node_span(value.syntax()),
                ));
                None
            }
        }
    }

    fn glyph_host_ref(&mut self, value: &ValueExpr) -> Option<GlyphHostRefIr> {
        let ValueExpr::Algebra(AlgebraExpr::Name(name)) = value else {
            self.diag(Diagnostic::error(
                codes::E2204,
                "right side of a glyph key must be a host-row column",
                node_span(value.syntax()),
            ));
            return None;
        };
        let span = name
            .ident_span()
            .unwrap_or_else(|| node_span(name.syntax()));
        let col_name = name.name().unwrap_or_default();
        match name.qualifier().as_deref() {
            None => self
                .resolve_host_column(&col_name, span, 0)
                .map(GlyphHostRefIr::Current),
            Some("outer") => self
                .resolve_host_column(&col_name, span, 1)
                .map(GlyphHostRefIr::Outer),
            Some(other) => {
                self.diag(Diagnostic::error(
                    codes::E2204,
                    format!("unknown glyph row-context qualifier `{other}`"),
                    node_span(name.syntax()),
                ));
                None
            }
        }
    }

    /// Search the host row-context chain (spec §14.27) for a column named
    /// `col_name`, beginning at index `start` (use `1` for `outer.`). The first
    /// match wins; an unresolved column is `E2204`.
    fn resolve_host_column(
        &mut self,
        col_name: &str,
        span: Span,
        start: usize,
    ) -> Option<ColumnRef> {
        let tables = self.row_context_tables.clone();
        for table in tables.iter().skip(start) {
            if let Some(dtype) = table.get(col_name) {
                return Some(ColumnRef {
                    name: col_name.to_string(),
                    dtype,
                    span,
                });
            }
            if table.has_unknown_columns() {
                return Some(ColumnRef {
                    name: col_name.to_string(),
                    dtype: DataType::Unknown,
                    span,
                });
            }
        }
        self.diag(Diagnostic::error(
            codes::E2204,
            format!("glyph key `{col_name}` is not available in the host row context"),
            span,
        ));
        None
    }

    fn glyph_number_arg(&mut self, arg: &Arg, label: &str) -> Option<f64> {
        match arg.value() {
            Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::Number) => {
                let value = lit.text().and_then(|text| text.parse::<f64>().ok())?;
                if value.is_finite() {
                    Some(value)
                } else {
                    self.diag(Diagnostic::error(
                        codes::E2206,
                        format!("{label} expects a finite number"),
                        node_span(lit.syntax()),
                    ));
                    None
                }
            }
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E2206,
                    format!("{label} expects a number"),
                    node_span(value.syntax()),
                ));
                None
            }
            None => None,
        }
    }

    fn glyph_string_arg(&mut self, arg: &Arg, label: &str) -> Option<String> {
        match arg.value() {
            Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::String) => {
                Some(string_value(&lit.text().unwrap_or_default()))
            }
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E2201,
                    format!("{label} expects a string literal"),
                    node_span(value.syntax()),
                ));
                None
            }
            None => None,
        }
    }

    fn glyph_bool_arg(&mut self, arg: &Arg, label: &str) -> Option<bool> {
        match arg.value() {
            Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::Bool) => {
                Some(lit.text().as_deref() == Some("true"))
            }
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E2201,
                    format!("{label} expects a boolean"),
                    node_span(value.syntax()),
                ));
                None
            }
            None => None,
        }
    }
}

fn match_types_compatible(left: DataType, right: DataType) -> bool {
    left == DataType::Unknown
        || right == DataType::Unknown
        || left == right
        || matches!(
            (left, right),
            (DataType::Integer, DataType::Float) | (DataType::Float, DataType::Integer)
        )
}
