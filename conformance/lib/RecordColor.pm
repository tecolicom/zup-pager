package RecordColor;

# Record the calls of Term::ANSIColor::Concise with their results.
# Used as "perl -MRecordColor t/xx.t" on the tests of the module, and
# directly by gen-color.pl.  Each record is written to the file in
# $RECORD_OUT as a line of JSON.
#
# The colors are applied again with an empty cache for the record:
# ansi_color keeps the pairs of the specs it has seen, whatever the
# settings were at the time, and the records are to show the result
# for the settings they carry.

use v5.26;
use warnings;
use utf8;
use JSON::PP ();
use Term::ANSIColor::Concise ();

our @CARP_NOT = qw(Term::ANSIColor::Concise);

our $json = JSON::PP->new->ascii->canonical;
our $ID = $0;
my $fh;
my $count = 0;
our $depth = 0;

if (my $file = $ENV{RECORD_OUT}) {
    open $fh, '>>', $file or die "$file: $!";
    $fh->autoflush(1);
}

sub write_record {
    my %rec = @_;
    $fh or return;
    say $fh $json->encode({ id => sprintf("%s#%d", $ID, ++$count), %rec });
}

my %var = (
    rgb24         => 'RGB24',
    linear_256    => 'LINEAR_256',
    linear_gray   => 'LINEAR_GRAY',
    no_reset_el   => 'NO_RESET_EL',
    split_ansi    => 'SPLIT_ANSI',
    no_cumulative => 'NO_CUMULATIVE',
    no_color      => 'NO_COLOR',
);

# The settings of the module at the time of the call.
sub options {
    no strict 'refs';
    +{ map { $_ => ${"Term::ANSIColor::Concise::$var{$_}"} ? 1 : 0 } keys %var };
}

# Results which go through the color spaces or the modifiers, or come
# from hex values of three or more digits a component, are compared
# by their nearness.
sub class {
    my $spec = shift;
    $spec =~ /(?:hsl|lch|lab)\(/i
	|| $spec =~ /[)>0-9a-f][-+=*%][a-z]/i
	|| $spec =~ /#[0-9a-f]{9,}/i
	? 'approx' : 'exact';
}

# Call the code, and record the outermost call with what $make makes
# of the result.
sub call {
    my($code, $args, $make) = @_;
    return $code->(@$args) if $depth;
    local $depth = 1;
    my @out;
    my $ok = eval { @out = $code->(@$args); 1 };
    my $err = $@;
    if (my %rec = $make->($ok, @out)) {
	delete $rec{out} if not $ok;
	write_record(%rec, $ok ? () : (err => JSON::PP::true));
    }
    $ok or die $err;
    wantarray ? @out : $out[-1];
}

no warnings 'redefine';

my $T = 'Term::ANSIColor::Concise';

{
    my $orig = \&Term::ANSIColor::Concise::ansi_code;
    *Term::ANSIColor::Concise::ansi_code = sub {
	my($spec) = @_;
	call $orig, \@_, sub {
	    my($ok, @out) = @_;
	    defined $spec && !ref $spec or return;
	    (op => 'code', spec => $spec, opt => options(), class => class($spec),
	     out => $out[0]);
	};
    };
}
{
    my $orig = \&Term::ANSIColor::Concise::ansi_pair;
    *Term::ANSIColor::Concise::ansi_pair = sub {
	my($spec) = @_;
	my @r = call $orig, \@_, sub {
	    my($ok, @out) = @_;
	    defined $spec && !ref $spec or return;
	    (op => 'pair', spec => $spec, opt => options(), class => class($spec),
	     out => { start => $out[0], end => $out[1], el => $out[2] + 0 });
	};
	wantarray ? @r : $r[-1];
    };
}
{
    my $orig = \&Term::ANSIColor::Concise::color_object;
    *Term::ANSIColor::Concise::color_object = sub {
	my($spec) = @_;
	call $orig, \@_, sub {
	    my($ok, @out) = @_;
	    defined $spec && !ref $spec or return;
	    # the color goes through Graphics::ColorObject anyway
	    (op => 'object', spec => $spec, opt => options(), class => 'approx',
	     out => $ok ? [ map $_ + 0, $out[0]->rgb ] : undef);
	};
    };
}

# Record each pair of a spec and a text, applied with an empty cache.
sub record_apply {
    my @arg = @_;
    while (@arg >= 2) {
	my($spec, $text) = splice @arg, 0, 2;
	defined $text or next;
	for my $color (ref $spec eq 'ARRAY' ? @$spec : $spec) {
	    defined $color && !ref $color or last;
	    my $out = eval { Term::ANSIColor::Concise::cached_ansi_color({}, $color, $text) };
	    write_record(op => 'apply', spec => $color, text => $text,
			 opt => options(), class => class($color),
			 defined $out ? (out => $out) : (err => JSON::PP::true));
	    defined $out or last;
	    $text = $out;
	}
    }
}

for my $name (qw(ansi_color ansi_color_24)) {
    no strict 'refs';
    my $orig = \&{"${T}::$name"};
    *{"${T}::$name"} = sub {
	return $orig->(@_) if $depth;
	if ($name eq 'ansi_color_24') {
	    local $Term::ANSIColor::Concise::RGB24 = 1;
	    local $depth = 1;
	    record_apply(@_);
	} else {
	    local $depth = 1;
	    record_apply(@_);
	}
	local $depth = 1;
	$orig->(@_);
    };
}

1;
