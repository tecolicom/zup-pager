#!/usr/bin/env perl
# Make data/border.jsonl: the border styles of App::ansicolumn.
# usage: gen-border.pl path/to/ANSI-Tools > data/border.jsonl
use v5.26;
use warnings;
use utf8;
use Cwd qw(abs_path);
use JSON::PP;

my $tools;
BEGIN {
    $tools = abs_path(shift(@ARGV) // die "usage: $0 path/to/ANSI-Tools\n");
}
use lib "$tools/App-ansicolumn/lib";
use App::ansicolumn;
use App::ansicolumn::Border;
use App::ansicolumn::default;	# star and square

my $json = JSON::PP->new->ascii->canonical;
say $json->encode({ meta => { perl => sprintf('%vd', $^V),
			      modules => { 'App::ansicolumn' => App::ansicolumn->VERSION } } });

my @styles = App::ansicolumn::Border->new->styles;
my @cases = (
    (map { [ $_ ] } @styles),
    [ 'heavy-box' ], [ 'frame:cb' ], [ 'inner-box' ], [ 'box:-c' ], [ 'box::lr' ],
    [ 'box+line:c' ], [ 'hline:tb+box:lr' ], [ 'none:t' ], [ 'box:nesw' ], [ 'frame::tb' ],
    [ 'box', [ 0, 0 ] ], [ 'box', [ 2, 0 ] ], [ 'heavy_frame', [ 0, 3 ] ],
    # the gap between the panes
    (map { [ $_ ] } qw(box:1 box:0 frame:0 frame:bc1 frame::bc1 fat-box:0 box:-1 box:-b2 box::b1
		       box:tlrc1:b box+box:c1 box:1+heavy-box:c box:1+box:c vbar:c1+vbar:t hline:1
		       line:3 shadow:2 left-bracket:1 box:10 box:c1b box:1:b1 box:1:1)),
    [ 'box:2', [ 0, 0 ] ],
    [ 'nosuch' ], [ 'box:x' ], [ 'box+nosuch' ], [ 'box::q' ], [ '' ],
    );

my %count;
for (@cases) {
    my($style, $inset) = @$_;
    my $name = $style =~ s/\W/_/gr || 'empty';
    my $id = sprintf "border:%s#%d", $name, $count{$name}++;
    my %rec = (id => $id, style => $style, inset => $inset);
    my $b = eval { App::ansicolumn::Border->new->style($style) };
    if (not $b) {
	$rec{err} = JSON::PP::true;
    } else {
	$b->inset(@$inset) if $inset;
	$rec{get} = {
	    (map { $_ => $b->get($_) } qw(top bottom)),
	    (map { my $p = $_; $p => [ map { $b->get($p, $_) } 0 .. 2 ] } qw(left center right)),
	};
	$rec{geometry} = { $b->geometry };
    }
    say $json->encode(\%rec);
}
