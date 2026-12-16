// Copyright (c) 2020 Google LLC All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.

use std::fmt::Write;
use {
    crate::{
        errors::Errors,
        parse_attrs::{Description, FieldKind, TypeAttrs},
        Optionality, StructField,
    },
    argh_shared::INDENT,
    proc_macro2::{Span, TokenStream},
    quote::{format_ident, quote},
};

const SECTION_SEPARATOR: &str = "\n\n";
type DeferredDescriptions = Vec<(usize, TokenStream)>;

/// Returns a `TokenStream` generating a `String` help message.
///
/// Note: `fields` entries with `is_subcommand.is_some()` will be ignored
/// in favor of the `subcommand` argument.
pub(crate) fn help(
    errors: &Errors,
    cmd_name_str_array_ident: syn::Ident,
    ty_attrs: &TypeAttrs,
    fields: &[StructField<'_>],
    subcommand: Option<&StructField<'_>>,
    help_triggers: &[String],
) -> TokenStream {
    let mut format_lit = "Usage: {command_name}".to_string();
    let mut description_args = Vec::new();

    let positional = fields.iter().filter(|f| {
        f.kind == FieldKind::Positional && f.attrs.greedy.is_none() && !f.attrs.hidden_help
    });
    let has_positional = positional.clone().next().is_some();
    let options = fields.iter().filter(|f| f.long_name.is_some() && !f.attrs.hidden_help);

    if let Some(usage) = &ty_attrs.usage {
        format_lit.push(' ');
        format_lit.push_str(&usage.value());
    } else {
        let has_explicit_usage = std::iter::empty()
            .chain(positional.clone())
            .chain(options.clone())
            .any(|p| p.attrs.usage);
        let positional = positional.clone().filter(|p| !has_explicit_usage || p.attrs.usage);
        let options = options.clone().filter(|p| !has_explicit_usage || p.attrs.usage);

        for option in options.clone() {
            format_lit.push(' ');
            option_usage(&mut format_lit, option);
        }

        if has_positional && subcommand.is_none() {
            format_lit.push_str(" [--]");
        }

        for arg in positional.clone() {
            format_lit.push(' ');
            positional_usage(&mut format_lit, arg);
        }

        let remain = fields.iter().filter(|f| {
            f.kind == FieldKind::Positional && f.attrs.greedy.is_some() && !f.attrs.hidden_help
        });
        for arg in remain {
            format_lit.push(' ');
            positional_usage(&mut format_lit, arg);
        }

        if let Some(subcommand) = subcommand {
            format_lit.push(' ');
            if !subcommand.optionality.is_required() {
                format_lit.push('[');
            }
            format_lit.push_str("<command>");
            if !subcommand.optionality.is_required() {
                format_lit.push(']');
            }
            format_lit.push_str(" [<args>]");
        }
    }

    format_lit.push_str(SECTION_SEPARATOR);

    let description = require_description(errors, Span::call_site(), &ty_attrs.description, "type");
    format_lit.push_str(&description);

    if has_positional {
        format_lit.push_str(SECTION_SEPARATOR);
        format_lit.push_str("Positional Arguments:");
        for arg in positional {
            positional_description(&mut format_lit, &mut description_args, arg);
        }
    }

    format_lit.push_str(SECTION_SEPARATOR);
    format_lit.push_str("Options:");
    for option in options {
        option_description(errors, &mut format_lit, &mut description_args, option);
    }
    option_description_format(
        &mut format_lit,
        &mut description_args,
        None,
        &help_triggers.join(", "),
        "display usage information",
    );

    let subcommand_calculation;
    let subcommand_format_arg;
    if let Some(subcommand) = subcommand {
        format_lit.push_str(SECTION_SEPARATOR);
        format_lit.push_str("Commands:{subcommands}");
        let subcommand_ty = subcommand.ty_without_wrapper;
        subcommand_format_arg = quote! { subcommands = subcommands, };
        subcommand_calculation = quote! {
            let subcommands = argh::print_subcommands(
                <#subcommand_ty as argh::SubCommands>::COMMANDS
                    .iter()
                    .copied()
                    .chain(
                        <#subcommand_ty as argh::SubCommands>::dynamic_commands()
                            .iter()
                            .copied())
            );
        };
    } else {
        subcommand_calculation = TokenStream::new();
        subcommand_format_arg = TokenStream::new()
    }

    lits_section(&mut format_lit, "Examples:", &ty_attrs.examples);

    lits_section(&mut format_lit, "Notes:", &ty_attrs.notes);

    if !ty_attrs.error_codes.is_empty() {
        format_lit.push_str(SECTION_SEPARATOR);
        format_lit.push_str("Error codes:");
        for (code, text) in &ty_attrs.error_codes {
            format_lit.push('\n');
            format_lit.push_str(INDENT);
            write!(format_lit, "{} {}", code, text.value()).unwrap();
        }
    }

    format_lit.push('\n');

    let mut argument_prefix = "__argh_description_".to_owned();
    while format_lit.contains(&argument_prefix) {
        argument_prefix.push('_');
    }
    let mut inserted_bytes = 0;
    let description_args = description_args
        .into_iter()
        .enumerate()
        .map(|(index, (offset, value))| {
            let argument = format_ident!("{argument_prefix}{index}");
            let placeholder = format!("{{{argument}}}");
            format_lit.insert_str(offset + inserted_bytes, &placeholder);
            inserted_bytes += placeholder.len();
            quote! { #argument = #value }
        })
        .collect::<Vec<_>>();

    quote! { {
        let command_name = #cmd_name_str_array_ident.join(" ");
        #subcommand_calculation
        format!(#format_lit, command_name = command_name, #subcommand_format_arg #(#description_args,)*)
    } }
}

/// A section composed of exactly just the literals provided to the program.
fn lits_section(out: &mut String, heading: &str, lits: &[syn::LitStr]) {
    if !lits.is_empty() {
        out.push_str(SECTION_SEPARATOR);
        out.push_str(heading);
        for lit in lits {
            let value = lit.value();
            for line in value.split('\n') {
                out.push('\n');
                out.push_str(INDENT);
                out.push_str(line);
            }
        }
    }
}

/// Add positional arguments like `[<foo>...]` to a help format string.
fn positional_usage(out: &mut String, field: &StructField<'_>) {
    if !field.optionality.is_required() {
        out.push('[');
    }
    if field.attrs.greedy.is_none() {
        out.push('<');
    }
    let name = field.positional_arg_name();
    out.push_str(&name);
    if matches!(field.optionality, Optionality::Repeating | Optionality::DefaultedRepeating(_)) {
        out.push_str("...");
    }
    if field.attrs.greedy.is_none() {
        out.push('>');
    }
    if !field.optionality.is_required() {
        out.push(']');
    }
}

/// Add options like `[-f <foo>]` to a help format string.
/// This function must only be called on options (things with `long_name.is_some()`)
fn option_usage(out: &mut String, field: &StructField<'_>) {
    // bookend with `[` and `]` if optional
    if !field.optionality.is_required() {
        out.push('[');
    }

    let long_name = field.long_name.as_ref().expect("missing long name for option");
    if let Some(short) = field.attrs.short.as_ref() {
        out.push('-');
        out.push(short.value());
    } else {
        out.push_str(long_name);
    }

    match field.kind {
        FieldKind::SubCommand | FieldKind::Positional => unreachable!(), // don't have long_name
        FieldKind::Switch => {}
        FieldKind::Option => {
            out.push_str(" <");
            if let Some(arg_name) = &field.attrs.arg_name {
                out.push_str(&arg_name.value());
            } else {
                out.push_str(long_name.trim_start_matches("--"));
            }
            if matches!(
                field.optionality,
                Optionality::Repeating | Optionality::DefaultedRepeating(_)
            ) {
                out.push_str("...");
            }
            out.push('>');
        }
    }

    if !field.optionality.is_required() {
        out.push(']');
    }
}

// TODO(cramertj) make it so this is only called at least once per object so
// as to avoid creating multiple errors.
pub fn require_description(
    errors: &Errors,
    err_span: Span,
    desc: &Option<Description>,
    kind: &str, // the thing being described ("type" or "field"),
) -> String {
    desc.as_ref().map(|d| d.content.value().trim().to_owned()).unwrap_or_else(|| {
        errors.err_span(
            err_span,
            &format!(
                "#[derive(FromArgs)] {} with no description.
Add a doc comment or an `#[argh(description = \"...\")]` attribute.",
                kind
            ),
        );
        "".to_string()
    })
}

/// Describes a positional argument like this:
///  hello       positional argument description
fn positional_description(
    out: &mut String,
    description_args: &mut DeferredDescriptions,
    field: &StructField<'_>,
) {
    let field_name = field.positional_arg_name();

    let mut description = String::from("");
    if let Some(desc) = &field.attrs.description {
        description = desc.content.value().trim().to_owned();
    }
    field_description(out, description_args, &field_name, &description)
}

fn field_description(
    out: &mut String,
    description_args: &mut DeferredDescriptions,
    name: &str,
    description: &str,
) {
    if description.contains(['{', '}']) && !has_positional_format_argument(description) {
        description_args.push((
            out.len(),
            quote! {
                argh::format_help_description(#name, &format!(#description))
            },
        ));
        return;
    }

    let info = argh_shared::CommandInfo { name, description, short: &'\0' };
    argh_shared::write_description(out, &info);
}

fn has_positional_format_argument(mut description: &str) -> bool {
    while let Some((_, field)) = description.split_once('{') {
        if let Some(rest) = field.strip_prefix('{') {
            description = rest;
        } else if matches!(field.trim_start().as_bytes().first(), Some(b'0'..=b'9' | b':' | b'}')) {
            return true;
        } else {
            description = field;
        }
    }
    false
}

/// Describes an option like this:
///  -f, --force       force, ignore minor errors. This description
///                    is so long that it wraps to the next line.
fn option_description(
    errors: &Errors,
    out: &mut String,
    description_args: &mut DeferredDescriptions,
    field: &StructField<'_>,
) {
    let short = field.attrs.short.as_ref().map(|s| s.value());
    let long_with_leading_dashes = field.long_name.as_ref().expect("missing long name for option");
    let description =
        require_description(errors, field.name.span(), &field.attrs.description, "field");

    option_description_format(out, description_args, short, long_with_leading_dashes, &description)
}

fn option_description_format(
    out: &mut String,
    description_args: &mut DeferredDescriptions,
    short: Option<char>,
    long_with_leading_dashes: &str,
    description: &str,
) {
    let mut name = String::new();
    if let Some(short) = short {
        name.push('-');
        name.push(short);
        name.push_str(", ");
    }
    name.push_str(long_with_leading_dashes);

    field_description(out, description_args, &name, description);
}
