package Record;

# Record the calls of Text::ANSI::Fold and Text::ANSI::Fold::Util with
# their results.  Used as "perl -MRecord t/xx.t" on the tests of the
# modules, and directly by gen-lib.pl.  Each record is written to the
# file in $RECORD_OUT as a line of JSON.

use v5.26;
use warnings;
use utf8;
use JSON::PP ();
use Text::ANSI::Fold ();
use Text::ANSI::Fold::Util ();

# errors are reported at the caller of the module, not here
our @CARP_NOT = qw(Text::ANSI::Fold);

our $json = JSON::PP->new->ascii->canonical;
our $ID = $0;
my $fh;
my $count = 0;
our $depth = 0;

my $default = Text::ANSI::Fold->new;
my @flag = qw(padding trim expand splitwide);
my @int  = qw(margin linebreak runin runout tabstop);
my @char = qw(padchar tabhead tabspace lefthalf righthalf);

if (my $file = $ENV{RECORD_OUT}) {
    open $fh, '>>', $file or die "$file: $!";
    $fh->autoflush(1);
}

sub write_record {
    my %rec = @_;
    $fh or return;
    say $fh $json->encode({ id => sprintf("%s#%d", $ID, ++$count), %rec });
}

# The settings other than the default, or undef if they cannot be
# written as data.
sub options {
    my($obj, %arg) = @_;
    my %o = (%$obj, map { $_ => $arg{$_} } grep defined $arg{$_}, keys %arg);
    return if ref $o{prefix};
    # tornwide is recorded only as splitwide
    if (defined(my $torn = $o{tornwide})) {
	return if $torn !~ /^(?:right|split)$/;
	$o{splitwide} = $torn eq 'split';
    }
    my %r;
    $_ and return for grep { length $o{$_} != 1 } @char;
    $r{width} = $o{width} + 0 if defined $o{width};
    for (@flag) { $r{$_} = 1 if $o{$_} }
    for (@int)  { $r{$_} = $o{$_} + 0 if $o{$_} != $default->{$_} }
    for (@char) { $r{$_} = $o{$_} if $o{$_} ne $default->{$_} }
    $r{boundary}  = $o{boundary} if ($o{boundary} // '') =~ /^(?:word|space)$/;
    $r{ambiguous} = 'wide' if $o{ambiguous} eq 'wide';
    $r{prefix}    = $o{prefix} if $o{prefix} ne '';
    # fold looks only at the object for discard
    my @discard = sort grep { $obj->{discard}{$_} } keys %{$obj->{discard}};
    $r{discard} = \@discard if @discard;
    \%r;
}

sub global { Text::ANSI::Fold->configure }

# Errors by defects of the module: a character with combining marks which
# is struck over, and SGR such as ESC[?1m after a full line.
my $IGNORE = qr/^(?:panic \(|parameter error)/;

# Call the original, and record the outermost call.
sub call {
    my($code, $args, $make) = @_;
    return $code->(@$args) if $depth;
    local $depth = 1;
    my @out;
    my $ok = eval { @out = $code->(@$args); 1 };
    my $err = $@;
    if ($ok || $err !~ $IGNORE and my %rec = $make->($ok, @out)) {
	delete $rec{out} if not $ok;
	write_record(%rec, $ok ? () : (err => JSON::PP::true));
    }
    $ok or die $err;
    @out;
}

no warnings 'redefine';

{
    my $orig = \&Text::ANSI::Fold::fold;
    *Text::ANSI::Fold::fold = sub {
	my($obj, $text, @opt) = @_;
	my $o = $depth ? undef : options(ref $obj ? $obj : global(), @opt);
	my @r = call $orig, \@_, sub {
	    my($ok, @out) = @_;
	    $o && defined $text && defined $o->{width} or return;
	    (op => 'fold', in => $text, opt => $o,
	     out => $ok ? [ @out[0, 1], $out[2] + 0 ] : undef);
	};
	wantarray ? @r : $r[-1];
    };
}
{
    my $orig = \&Text::ANSI::Fold::chops;
    *Text::ANSI::Fold::chops = sub {
	my($obj, %arg) = @_;
	my $text = $obj->{text};
	my $width = $arg{width} // $obj->{width};
	my $list = ref $width eq 'ARRAY' ? [ map $_ + 0, @$width ] : undef;
	my @length;
	my $o = $depth ? undef : options($obj, $list ? () : (width => $width));
	delete $o->{width} if $o and $list;
	my @r = call $orig, [ $obj, %arg, length => \@length ], sub {
	    my($ok, @out) = @_;
	    $o && defined $text && ($list || defined $width) or return;
	    (op => 'chops', in => $text, opt => $o, $list ? (widths => $list) : (),
	     out => [ \@out, [ map $_ + 0, @length ] ]);
	};
	@{$arg{length}} = @length if $arg{length};
	wantarray ? @r : scalar @r;
    };
}
{
    my $orig = \&Text::ANSI::Fold::ansi_unfold;
    my $wrap = sub {
	my($text, %opt) = @_;
	my @r = call $orig, \@_, sub {
	    my($ok, @out) = @_;
	    $ok && defined $text && !ref $text or return;
	    my %o;
	    $o{newline} = "$opt{newline}" if defined $opt{newline};
	    my $inter = $opt{interscript} // global()->{interscript};
	    $o{interscript} = $inter if $inter ne ' ';
	    (op => 'unfold', in => $text, opt => \%o, out => $out[0]);
	};
	wantarray ? @r : $r[-1];
    };
    *Text::ANSI::Fold::ansi_unfold = $wrap;
}
{
    my $orig = \&Text::ANSI::Fold::Util::width;
    *Text::ANSI::Fold::Util::width = sub {
	my($text) = @_;
	my @r = call $orig, \@_, sub {
	    my($ok, @out) = @_;
	    my $o = options(global()) // return;
	    my %o = map { $_ => $o->{$_} } grep exists $o->{$_}, qw(ambiguous expand tabstop);
	    defined $text or return;
	    (op => 'width', in => $text, opt => \%o, out => $out[0] + 0);
	};
	wantarray ? @r : $r[-1];
    };
}
{
    my $orig = \&Text::ANSI::Fold::Util::substr;
    *Text::ANSI::Fold::Util::substr = sub {
	my($text, $offset, $length, $replacement) = @_;
	my @r = call $orig, \@_, sub {
	    my($ok, @out) = @_;
	    my $o = options(global()) // return;
	    delete $o->{width};
	    defined $text or return;
	    (op => 'substr', in => $text, opt => $o, offset => $offset + 0,
	     defined $length ? (length => $length + 0) : (),
	     defined $replacement ? (replacement => $replacement) : (),
	     out => $out[0]);
	};
	wantarray ? @r : $r[-1];
    };
}

1;
